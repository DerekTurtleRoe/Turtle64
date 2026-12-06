$ErrorActionPreference = 'Stop'
$render = Join-Path $PSScriptRoot 'render.ps1'
$root = Join-Path ([IO.Path]::GetTempPath()) ("turtle64-winget-test-" + [guid]::NewGuid())
$sha = 'a' * 64

try {
    foreach ($case in @(
        @{ Channel = 'stable'; Version = '1.0.0'; Tag = 'v1.0.0'; Id = 'DerekTurtleRoe.Turtle64' },
        @{ Channel = 'nightly'; Version = '2026.12.4.11'; Tag = 'nightly-2026.12.4.11-r1-a1'; Id = 'DerekTurtleRoe.Turtle64.Nightly' }
    )) {
        $dir = & $render -Channel $case.Channel -Version $case.Version -Tag $case.Tag -Sha256 $sha -OutputRoot $root
        $files = @(Get-ChildItem -LiteralPath $dir -File)
        if ($files.Count -ne 3) { throw "Expected three manifests for $($case.Channel)." }
        foreach ($file in $files) {
            $content = [IO.File]::ReadAllText($file.FullName)
            if ($file.Name -notlike "$($case.Id).*" -or
                -not $content.Contains("PackageIdentifier: $($case.Id)") -or
                -not $content.Contains("PackageVersion: $($case.Version)") -or
                $content -match '@[A-Z_]+@') {
                throw "Incorrect manifest: $($file.Name)"
            }
        }
        $installer = [IO.File]::ReadAllText((Join-Path $dir "$($case.Id).installer.yaml"))
        if (-not $installer.Contains("/download/$($case.Tag)/") -or -not $installer.Contains($sha.ToUpperInvariant())) {
            throw "Incorrect installer URL or hash for $($case.Channel)."
        }
    }

    foreach ($case in @(
        @{ Channel = 'stable'; Version = '0.1.0'; Tag = 'v0.1.0' },
        @{ Channel = 'stable'; Version = '1.0.0'; Tag = 'v1.0.1' },
        @{ Channel = 'stable'; Version = '../1.0.0'; Tag = 'v../1.0.0' },
        @{ Channel = 'nightly'; Version = '2026.12.4.11'; Tag = 'nightly-2026.12.4.12-r1-a1' },
        @{ Channel = 'nightly'; Version = '2026.12.4.11'; Tag = 'nightly-2026.12.4.11-r1-a1/../../other' }
    )) {
        $rejected = $false
        try {
            & $render -Channel $case.Channel -Version $case.Version -Tag $case.Tag -Sha256 $sha -OutputRoot $root | Out-Null
        } catch {
            $rejected = $true
        }
        if (-not $rejected) { throw "Invalid release identity was accepted: $($case.Tag)" }
    }
    Write-Output 'Manifest rendering tests passed.'
} finally {
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}
