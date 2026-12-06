$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ("turtle64-release-test-" + [guid]::NewGuid())
$work = Join-Path $root 'work'
$remote = Join-Path $root 'remote.git'
$shell = (Get-Process -Id $PID).Path

function Run {
    param([Parameter(Position = 0, ValueFromRemainingArguments)][string[]]$Command)
    $ErrorActionPreference = 'Continue'
    & $Command[0] $Command[1..($Command.Count - 1)] 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Command failed: $($Command -join ' ')" }
}

function Check-Release {
    param([string]$Version, [bool]$Succeeds, [string]$ExpectedError = '')
    $ErrorActionPreference = 'Continue'
    $output = @(& $shell -NoProfile -File (Join-Path $work 'scripts\release-stable.ps1') -Version $Version -Yes 2>&1)
    $success = $LASTEXITCODE -eq 0
    if ($success -ne $Succeeds -or ($ExpectedError -and ($output -join "`n") -notlike "*$ExpectedError*")) {
        throw "Unexpected result for $Version : $($output -join "`n")"
    }
}

try {
    New-Item -ItemType Directory -Force $work, (Join-Path $work 'scripts'), (Join-Path $work 'src'), (Join-Path $root 'hooks') | Out-Null
    Copy-Item (Join-Path $PSScriptRoot 'release-stable.ps1') (Join-Path $work 'scripts')
    @'
[package]
name = "release-test"
version = "0.1.0"
edition = "2021"
'@ | Set-Content -Encoding utf8 (Join-Path $work 'Cargo.toml')
    'fn main() {}' | Set-Content -Encoding utf8 (Join-Path $work 'src\main.rs')
    'target/' | Set-Content -Encoding utf8 (Join-Path $work '.gitignore')
    Run git init --bare $remote
    Run git --git-dir $remote symbolic-ref HEAD refs/heads/main
    Push-Location $work
    try {
        Run git init -b main
        Run git config user.name 'Release Test'
        Run git config user.email 'release-test@example.invalid'
        Run git config commit.gpgsign false
        Run git config core.hooksPath (Join-Path $root 'hooks')
        Run git remote add origin $remote
        Run cargo check
        Run git add --all
        Run git commit -m 'Initial fixture' -m 'Co-authored-by: Copilot App <223556219+Copilot@users.noreply.github.com>'
        Run git push origin main

        Check-Release '0.2.0' $false 'Stable versions must be'
        'dirty' | Set-Content -Encoding utf8 (Join-Path $work 'untracked.txt')
        Check-Release '1.0.0' $false 'working tree changes'
        Remove-Item -LiteralPath (Join-Path $work 'untracked.txt')

        $cancel = @('no' | & $shell -NoProfile -File (Join-Path $work 'scripts\release-stable.ps1') -Version '1.0.0' 2>&1)
        if ($LASTEXITCODE -ne 0 -or ($cancel -join "`n") -notlike '*Cancelled; no changes made.*' -or
            @(git status --porcelain).Count -ne 0) { throw 'Cancellation did not leave the checkout clean.' }

        Check-Release '1.0.0' $true
        $head = (& git rev-parse HEAD).Trim()
        $tagHead = (& git --git-dir $remote rev-parse 'refs/tags/v1.0.0').Trim()
        $branchHead = (& git --git-dir $remote rev-parse 'refs/heads/main').Trim()
        if ($head -ne $tagHead -or $head -ne $branchHead) { throw 'Release commit and pushed refs differ.' }
        if ((Get-Content -Raw Cargo.toml) -notmatch '(?m)^version = "1\.0\.0"\r?$' -or
            (Get-Content -Raw Cargo.lock) -notmatch '(?ms)name = "release-test"\r?\nversion = "1\.0\.0"') {
            throw 'Manifest and lockfile version were not updated.'
        }
        Check-Release '1.0.0' $false 'already exists'
        Check-Release '0.9.9' $false 'Stable versions must be'

        Run git branch other
        Run git switch other
        Check-Release '1.1.0' $false 'default branch'
        Run git switch main
        Run git commit --allow-empty -m 'Unpushed work' -m 'Co-authored-by: Copilot App <223556219+Copilot@users.noreply.github.com>'
        Check-Release '1.1.0' $false 'synchronize'
        Run git push origin main

        $manifest = (Get-Content -Raw Cargo.toml).Replace('version = "1.0.0"', 'version = "1.1.0"')
        [IO.File]::WriteAllText((Join-Path $work 'Cargo.toml'), $manifest)
        Run cargo check
        Run git add -- Cargo.toml Cargo.lock
        Run git commit -m 'Prepare version' -m 'Co-authored-by: Copilot App <223556219+Copilot@users.noreply.github.com>'
        Run git push origin main
        $preparedHead = (& git rev-parse HEAD).Trim()
        Check-Release '1.0.1' $false 'Refusing to downgrade'
        Check-Release '1.1.0' $true
        if ((& git --git-dir $remote rev-parse 'refs/tags/v1.1.0').Trim() -ne $preparedHead) {
            throw 'A prepared version should be tagged without an extra commit.'
        }
        Write-Output 'Stable release script tests passed.'
    } finally {
        Pop-Location
    }
} finally {
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}
