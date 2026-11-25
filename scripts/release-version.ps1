[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [ValidateSet('show', 'set', 'next')]
    [string] $Action = 'show',

    [string] $Version,

    [ValidateSet('patch', 'minor', 'major')]
    [string] $Part = 'patch'
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$cargoToml = Join-Path $repoRoot 'Cargo.toml'
$cargoLock = Join-Path $repoRoot 'Cargo.lock'
$uiPackage = Join-Path $repoRoot 'ui/package.json'
$uiLock = Join-Path $repoRoot 'ui/package-lock.json'

function Get-WorkspaceVersion {
    $inWorkspacePackage = $false
    foreach ($line in [IO.File]::ReadAllLines($cargoToml)) {
        if ($line -match '^\s*\[.*\]\s*$') {
            $inWorkspacePackage = $line.Trim() -eq '[workspace.package]'
            continue
        }
        if ($inWorkspacePackage -and $line -match '^\s*version\s*=\s*"([^"]+)"') {
            return $Matches[1]
        }
    }
    throw 'Cargo.toml has no version in [workspace.package].'
}

function Get-UiVersion {
    $manifest = Get-Content -LiteralPath $uiPackage -Raw | ConvertFrom-Json
    return [string] $manifest.version
}

function Get-NextVersion([string] $Current, [string] $BumpPart) {
    if ($Current -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
        throw "Current version '$Current' is not a stable X.Y.Z version."
    }
    [long] $major = $Matches[1]
    [long] $minor = $Matches[2]
    [long] $patch = $Matches[3]
    switch ($BumpPart) {
        'major' { $major++; $minor = 0; $patch = 0 }
        'minor' { $minor++; $patch = 0 }
        'patch' { $patch++ }
    }
    return "$major.$minor.$patch"
}

function Set-WorkspaceVersion([string] $NewVersion) {
    $text = [IO.File]::ReadAllText($cargoToml)
    $inWorkspacePackage = $false
    $lines = [regex]::Split($text, '\r?\n')
    $changed = $false
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^\s*\[.*\]\s*$') {
            $inWorkspacePackage = $lines[$i].Trim() -eq '[workspace.package]'
            continue
        }
        if ($inWorkspacePackage -and $lines[$i] -match '^\s*version\s*=\s*"[^"]+"') {
            $indent = [regex]::Match($lines[$i], '^\s*').Value
            $lines[$i] = "${indent}version = `"$NewVersion`""
            $changed = $true
            break
        }
    }
    if (-not $changed) { throw 'Could not update [workspace.package].version.' }
    $newline = if ($text.Contains("`r`n")) { "`r`n" } else { "`n" }
    [IO.File]::WriteAllText($cargoToml, ($lines -join $newline), [Text.UTF8Encoding]::new($false))
}

if ($Action -eq 'show') {
    $workspaceVersion = Get-WorkspaceVersion
    $uiVersion = Get-UiVersion
    if ($workspaceVersion -ne $uiVersion) {
        throw "Version mismatch: Cargo workspace is $workspaceVersion; UI package is $uiVersion."
    }
    Write-Output $workspaceVersion
    exit 0
}

$oldVersion = Get-WorkspaceVersion
$oldUiVersion = Get-UiVersion
if ($oldVersion -ne $oldUiVersion) {
    throw "Version mismatch before update: Cargo workspace is $oldVersion; UI package is $oldUiVersion."
}

if ($Action -eq 'next') {
    $Version = Get-NextVersion $oldVersion $Part
} elseif (-not $Version) {
    throw 'Action set requires -Version X.Y.Z.'
}

if ($Version -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
    throw "Version '$Version' must use stable X.Y.Z format without leading zeroes."
}

$snapshots = @{}
foreach ($path in @($cargoToml, $cargoLock, $uiPackage, $uiLock)) {
    $snapshots[$path] = [IO.File]::ReadAllBytes($path)
}

try {
    Set-WorkspaceVersion $Version
    Push-Location $repoRoot
    try {
        & npm version $Version --no-git-tag-version --allow-same-version --prefix ui
        if ($LASTEXITCODE -ne 0) { throw "npm version exited with code $LASTEXITCODE." }
        & cargo metadata --offline --format-version 1 --manifest-path $cargoToml | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "cargo metadata exited with code $LASTEXITCODE." }
    } finally {
        Pop-Location
    }
    $reported = Get-WorkspaceVersion
    $reportedUi = Get-UiVersion
    if ($reported -ne $Version -or $reportedUi -ne $Version) {
        throw "Version update mismatch after edit: Cargo=$reported UI=$reportedUi expected=$Version."
    }
} catch {
    foreach ($path in $snapshots.Keys) {
        [IO.File]::WriteAllBytes($path, $snapshots[$path])
    }
    throw
}

Write-Output "$oldVersion -> $Version"
Write-Output 'Updated Cargo.toml, Cargo.lock, ui/package.json, and ui/package-lock.json.'
