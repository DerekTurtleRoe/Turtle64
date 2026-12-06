param(
    [Parameter(Mandatory)][ValidateSet('stable', 'nightly')][string]$Channel,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Tag,
    [Parameter(Mandatory)][ValidatePattern('^[0-9A-Fa-f]{64}$')][string]$Sha256,
    [Parameter(Mandatory)][string]$OutputRoot
)

$ErrorActionPreference = 'Stop'
if ($Channel -eq 'stable') {
    if ($Version -notmatch '^([1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$' -or $Tag -cne "v$Version") {
        throw 'Stable release tag and version do not match.'
    }
    $id = 'DerekTurtleRoe.Turtle64'
    $name = 'Turtle64'
    $moniker = 'turtle64'
} else {
    if ($Version -notmatch '^\d+\.\d+\.\d+\.\d+$' -or $Tag -cnotmatch "^nightly-$([regex]::Escape($Version))-r\d+-a\d+$") {
        throw 'Nightly release tag and version do not match.'
    }
    $id = 'DerekTurtleRoe.Turtle64.Nightly'
    $name = 'Turtle64 Nightly'
    $moniker = 'turtle64-nightly'
}

$out = Join-Path (Join-Path $OutputRoot $id) $Version
New-Item -ItemType Directory -Force $out | Out-Null
$templates = Get-ChildItem (Join-Path $PSScriptRoot '*.template')
if ($templates.Count -ne 3) { throw 'Expected exactly three manifest templates.' }
foreach ($template in $templates) {
    $suffix = $template.Name.Substring('DerekTurtleRoe.Turtle64'.Length) -replace '\.template$', ''
    $content = [IO.File]::ReadAllText($template.FullName)
    foreach ($pair in @{
        '@PACKAGE_ID@' = $id
        '@PACKAGE_NAME@' = $name
        '@MONIKER@' = $moniker
        '@VERSION@' = $Version
        '@TAG@' = $Tag
        '@SHA256@' = $Sha256.ToUpperInvariant()
    }.GetEnumerator()) {
        $content = $content.Replace($pair.Key, $pair.Value)
    }
    if ($content -match '@[A-Z_]+@') { throw "Unresolved placeholder in $($template.Name)" }
    [IO.File]::WriteAllText((Join-Path (Resolve-Path $out) "$id$suffix"), $content, [Text.UTF8Encoding]::new($false))
}
Write-Output $out
