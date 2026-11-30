[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'High')]
param(
    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string] $ReleaseTokenEntry,

    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string] $UpdaterKeyEntry,

    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string] $LeakTermsEntry,

    [Parameter()]
    [ValidateNotNullOrEmpty()]
    [string] $UpdaterKeyPasswordEntry,

    [Parameter()]
    [ValidateSet('inovacc/sounding')]
    [string] $Repository = 'inovacc/sounding'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$wardenCommand = Get-Command warden -ErrorAction Stop
$wardenPath = $wardenCommand.Source
if (-not $wardenPath) {
    throw 'The warden command must resolve to an executable.'
}

$entries = @(
    [pscustomobject]@{ Name = 'RELEASES_REPO_TOKEN'; Path = $ReleaseTokenEntry },
    [pscustomobject]@{ Name = 'TAURI_SIGNING_PRIVATE_KEY_SOUNDING'; Path = $UpdaterKeyEntry },
    [pscustomobject]@{ Name = 'LEAK_TERMS'; Path = $LeakTermsEntry }
)
if ($UpdaterKeyPasswordEntry) {
    $entries += [pscustomobject]@{
        Name = 'TAURI_SIGNING_PRIVATE_KEY_PASSWORD_SOUNDING'
        Path = $UpdaterKeyPasswordEntry
    }
}

$duplicatePaths = @($entries | Group-Object { $_.Path.ToLowerInvariant() } | Where-Object Count -gt 1)
if ($duplicatePaths.Count -gt 0) {
    throw 'Each GitHub Actions secret must use a distinct Warden entry.'
}

function Invoke-WardenCapture {
    param([Parameter(Mandatory)][string[]] $Arguments)

    $output = & $wardenPath @Arguments
    $exitCode = $LASTEXITCODE
    if ($exitCode -ne 0) {
        throw "Warden command failed (exit $exitCode): warden $($Arguments[1..([Math]::Min(3, $Arguments.Count - 1))] -join ' ')"
    }
    return ,$output
}

# Check every source before writing anything, so a missing Warden entry cannot leave a partial set.
foreach ($entry in $entries) {
    $jsonLines = Invoke-WardenCapture -Arguments @(
        '--profile', 'prod', 'data', 'search', '--base', $entry.Path,
        '--scope', 'base', '--class', 'secret', '--json'
    )
    try {
        $result = ($jsonLines -join [Environment]::NewLine) | ConvertFrom-Json -ErrorAction Stop
    } catch {
        throw "Warden did not return readable metadata for entry '$($entry.Path)'. No GitHub secrets were changed."
    }

    $sourceObjects = @($result.objects | Where-Object {
        $_.profile -eq 'prod' -and $_.path -ieq $entry.Path -and $_.class -eq 'secret'
    })
    if ($sourceObjects.Count -ne 1) {
        throw "Warden entry '$($entry.Path)' was not found as exactly one production secret. No GitHub secrets were changed."
    }

    $source = $sourceObjects[0]
    if ($source.env -ne 'prod' -or @($source.missing).Count -gt 0) {
        throw "Warden entry '$($entry.Path)' must have complete metadata and env=prod. No GitHub secrets were changed."
    }

    $expiredLines = Invoke-WardenCapture -Arguments @(
        '--profile', 'prod', 'data', 'search', 'until<now', '--base', $entry.Path,
        '--scope', 'base', '--class', 'secret', '--json'
    )
    try {
        $expiredResult = ($expiredLines -join [Environment]::NewLine) | ConvertFrom-Json -ErrorAction Stop
    } catch {
        throw "Warden could not check the validity date for '$($entry.Path)'. No GitHub secrets were changed."
    }
    if (@($expiredResult.objects).Count -gt 0) {
        throw "Warden entry '$($entry.Path)' is expired. No GitHub secrets were changed."
    }
}

# Confirm Warden can reach the exact Actions secret target before publishing any values.
$null = Invoke-WardenCapture -Arguments @(
    '--profile', 'prod', 'github', 'secret', 'list', '--repo', $Repository
)

foreach ($entry in $entries) {
    $action = "Publish $($entry.Name) from Warden entry $($entry.Path)"
    if (-not $PSCmdlet.ShouldProcess($Repository, $action)) {
        continue
    }

    $arguments = @(
        '--profile', 'prod', 'github', 'secret', 'set', $entry.Name,
        '--from', $entry.Path, '--repo', $Repository, '--confirm', $Repository
    )
    $output = & $wardenPath @arguments
    $exitCode = $LASTEXITCODE
    if ($exitCode -ne 0) {
        throw "Warden could not publish '$($entry.Name)' (exit $exitCode). Earlier secrets may already have been updated."
    }
    $output
}

if ($WhatIfPreference) {
    Write-Output 'WhatIf: no GitHub Actions secrets were changed.'
    return
}

# Read back names only; Warden never returns secret values from this command.
$publishedLines = Invoke-WardenCapture -Arguments @(
    '--profile', 'prod', 'github', 'secret', 'list', '--repo', $Repository
)
$publishedText = $publishedLines -join [Environment]::NewLine
$missingNames = @($entries | Where-Object {
    $pattern = '(?m)^\s*' + [regex]::Escape($_.Name) + '\s'
    $publishedText -notmatch $pattern
})
if ($missingNames.Count -gt 0) {
    $names = ($missingNames | ForEach-Object Name) -join ', '
    throw "Warden's Actions secret listing does not show: $names"
}
Write-Output $publishedText
