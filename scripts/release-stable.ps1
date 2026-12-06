<#
.SYNOPSIS
Prepares and pushes a stable Turtle64 release and its tag.
.DESCRIPTION
Requires a clean checkout synchronized with origin's default branch. Validates
the version and tag, checks the build, then commits version changes if needed
and pushes the branch and tag. Review local Git state if a later step fails.
.PARAMETER Version
Stable MAJOR.MINOR.PATCH version, starting at 1.0.0.
.PARAMETER Yes
Skip the interactive confirmation; intended for automation.
.EXAMPLE
.\scripts\release-stable.ps1 -Version 1.0.0
#>
param(
    [Parameter(Mandatory)]
    [string]$Version,
    [switch]$Yes
)

$ErrorActionPreference = 'Stop'

function Invoke-Git {
    param([Parameter(Position = 0, ValueFromRemainingArguments)][string[]]$GitArgs)
    $ErrorActionPreference = 'Continue'
    $output = @(& git @GitArgs 2>&1)
    if ($LASTEXITCODE -ne 0) {
        throw "git $($GitArgs -join ' ') failed: $($output -join "`n")"
    }
    return $output
}

if ($Version -cnotmatch '^([1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
    throw 'Stable versions must be MAJOR.MINOR.PATCH with MAJOR at least 1 (for example 1.0.0).'
}

$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    $gitRoot = [IO.Path]::GetFullPath(@(Invoke-Git rev-parse --show-toplevel)[0])
    if ($gitRoot.TrimEnd('\', '/') -ne $root.TrimEnd('\', '/')) {
        throw 'The Turtle64 directory must be the root of its Git repository.'
    }
    if (@(Invoke-Git status --porcelain --untracked-files=normal).Count -ne 0) {
        throw 'Commit or otherwise resolve all working tree changes before releasing.'
    }

    $branch = @(Invoke-Git symbolic-ref --quiet --short HEAD)[0]
    $remoteInfo = @(Invoke-Git ls-remote --symref origin HEAD)
    $defaultRef = @($remoteInfo | Where-Object { $_ -match '^ref: (refs/heads/.+)\s+HEAD$' })
    $remoteHead = @($remoteInfo | Where-Object { $_ -match '^[0-9a-fA-F]+\s+HEAD$' })
    if ($defaultRef.Count -ne 1 -or $remoteHead.Count -ne 1) {
        throw 'Could not determine the default branch and HEAD of origin.'
    }
    $defaultBranch = ($defaultRef[0] -split '\s+')[1].Substring('refs/heads/'.Length)
    $remoteCommit = ($remoteHead[0] -split '\s+')[0]
    $localCommit = @(Invoke-Git rev-parse HEAD)[0]
    if ($branch -cne $defaultBranch -or $localCommit -cne $remoteCommit) {
        throw "Check out and synchronize origin's default branch ($defaultBranch) before releasing."
    }

    $tag = "v$Version"
    $localTags = @(Invoke-Git tag --list $tag)
    $remoteTags = @(Invoke-Git ls-remote --tags origin "refs/tags/$tag")
    if ($localTags.Count -ne 0 -or $remoteTags.Count -ne 0) {
        throw "Tag $tag already exists locally or on origin; no existing tag will be changed."
    }

    $manifestPath = Join-Path $root 'Cargo.toml'
    $manifest = [IO.File]::ReadAllText($manifestPath)
    $package = [regex]::Match($manifest, '(?ms)^\[package\]\s*\r?\n.*?(?=^\[|\z)')
    if (-not $package.Success) { throw 'Could not find the Cargo.toml package section.' }
    $versionPattern = '(?m)^(?<prefix>version\s*=\s*")(?<version>[^"]+)(?<suffix>"[^\r\n]*)(?=\r?$)'
    $matches = [regex]::Matches($package.Value, $versionPattern)
    if ($matches.Count -ne 1) { throw 'Expected exactly one package version in Cargo.toml.' }
    $oldVersion = $matches[0].Groups['version'].Value
    try {
        $oldParts = [version]$oldVersion
        $newParts = [version]$Version
    } catch {
        throw "Cannot compare Cargo.toml version '$oldVersion' with '$Version'."
    }
    if ($newParts -lt $oldParts) { throw "Refusing to downgrade from $oldVersion to $Version." }

    Write-Host "Release $Version from $branch at $localCommit."
    Write-Host 'This will update Cargo.toml and Cargo.lock if needed, commit those changes, and push the branch and release tag to origin.'
    if (-not $Yes -and (Read-Host "Type $tag to continue") -cne $tag) {
        Write-Host 'Cancelled; no changes made.'
        return
    }

    if ($oldVersion -cne $Version) {
        $updatedPackage = ([regex]::new($versionPattern)).Replace($package.Value, "`${prefix}$Version`${suffix}", 1)
        $updatedManifest = $manifest.Substring(0, $package.Index) + $updatedPackage + $manifest.Substring($package.Index + $package.Length)
        [IO.File]::WriteAllText($manifestPath, $updatedManifest, [Text.UTF8Encoding]::new($false))
    }

    & cargo check
    if ($LASTEXITCODE -ne 0) {
        throw 'cargo check failed. Review the working tree and fix the error before retrying.'
    }

    $changes = @(Invoke-Git status --porcelain --untracked-files=normal)
    foreach ($change in $changes) {
        if ($change -notmatch '^ M (Cargo\.toml|Cargo\.lock)$') {
            throw "Unexpected working tree change after cargo check: $change. Review it before retrying."
        }
    }
    if ($changes.Count -gt 0) {
        Invoke-Git add -- Cargo.toml Cargo.lock | Out-Null
        Invoke-Git commit -m "Release $tag" -m 'Co-authored-by: Copilot App <223556219+Copilot@users.noreply.github.com>' | Out-Host
    }
    Invoke-Git push origin "HEAD:refs/heads/$branch" | Out-Host
    Invoke-Git tag $tag
    try {
        Invoke-Git push origin "refs/tags/$tag" | Out-Host
    } catch {
        throw "Tag $tag was created locally but could not be pushed. After resolving the error, run: git push origin refs/tags/$tag`n$_"
    }
    Write-Host "Pushed $tag. GitHub Actions will build and publish the release."
} finally {
    Pop-Location
}
