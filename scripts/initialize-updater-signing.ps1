[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'High')]
param(
    [Parameter()]
    [ValidateNotNullOrEmpty()]
    [string] $WardenEntry = 'Sounding/Release/tauri-updater',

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

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$configPath = Join-Path $repoRoot 'crates\app\tauri.conf.json'
if (-not (Test-Path -LiteralPath $configPath -PathType Leaf)) {
    throw "Tauri configuration was not found at '$configPath'."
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

function Find-MinSignPublicKey {
    param([Parameter(Mandatory)][string[]] $Candidates)

    foreach ($candidate in $Candidates) {
        foreach ($match in [regex]::Matches($candidate, '[A-Za-z0-9+/=]{64,}')) {
            try {
                $decoded = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($match.Value))
                if ($decoded.StartsWith('untrusted comment: minisign public key:', [StringComparison]::Ordinal)) {
                    return $match.Value
                }
            } catch {
                continue
            }
        }
    }
    return $null
}

if (-not $PSCmdlet.ShouldProcess(
        $Repository,
        "Generate a first Tauri updater key, store it in Warden entry '$WardenEntry', update the app public key, and publish TAURI_SIGNING_PRIVATE_KEY_SOUNDING"
    )) {
    return
}

# Refuse to replace an existing Warden source or GitHub secret. This command initializes a key once.
$sourceLines = Invoke-WardenCapture -Arguments @(
    '--profile', 'prod', 'data', 'search', '--base', $WardenEntry,
    '--scope', 'base', '--class', 'secret', '--json'
)
$sourceResult = ($sourceLines -join [Environment]::NewLine) | ConvertFrom-Json -ErrorAction Stop
if (@($sourceResult.objects).Count -gt 0) {
    throw "Warden entry '$WardenEntry' already exists; refusing to replace it."
}
$secretLines = Invoke-WardenCapture -Arguments @(
    '--profile', 'prod', 'github', 'secret', 'list', '--repo', $Repository
)
if (($secretLines -join [Environment]::NewLine) -match '(?m)^\s*TAURI_SIGNING_PRIVATE_KEY_SOUNDING\s') {
    throw 'TAURI_SIGNING_PRIVATE_KEY_SOUNDING already exists in GitHub; refusing to replace it.'
}

$temporaryKeyPath = Join-Path ([IO.Path]::GetTempPath()) ("sounding-updater-{0}.key" -f [guid]::NewGuid().ToString('N'))
$temporaryPublicPath = "$temporaryKeyPath.pub"
$temporaryConfigPath = "$configPath.$([guid]::NewGuid().ToString('N')).tmp"
try {
    Push-Location $repoRoot
    try {
        $generatorOutput = & cargo tauri signer generate --ci --write-keys $temporaryKeyPath 2>&1
        $generatorExitCode = $LASTEXITCODE
    } finally {
        Pop-Location
    }
    if ($generatorExitCode -ne 0 -or -not (Test-Path -LiteralPath $temporaryKeyPath -PathType Leaf)) {
        throw "Tauri signer generation failed (exit $generatorExitCode); no key was stored or published."
    }

    $publicCandidates = @($generatorOutput | ForEach-Object { [string] $_ })
    if (Test-Path -LiteralPath $temporaryPublicPath -PathType Leaf) {
        $publicCandidates += Get-Content -LiteralPath $temporaryPublicPath -Raw
    }
    $publicCandidates = @($publicCandidates | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
    if ($publicCandidates.Count -eq 0) {
        throw 'Tauri did not emit a public key; no key was stored or published.'
    }
    $publicKey = Find-MinSignPublicKey -Candidates $publicCandidates
    if (-not $publicKey) {
        throw 'Tauri did not return a parseable Minisign public key; no key was stored or published.'
    }

    $configText = Get-Content -LiteralPath $configPath -Raw
    $publicKeyPattern = '"pubkey"\s*:\s*"[^"]+"'
    $publicKeyRegex = [regex]::new($publicKeyPattern)
    if ($publicKeyRegex.Matches($configText).Count -ne 1) {
        throw 'Expected exactly one updater pubkey in tauri.conf.json; no key was stored or published.'
    }
    $updatedConfig = $publicKeyRegex.Replace($configText, '"pubkey": "' + $publicKey + '"', 1)
    $null = $updatedConfig | ConvertFrom-Json -ErrorAction Stop
    [IO.File]::WriteAllText($temporaryConfigPath, $updatedConfig, [Text.UTF8Encoding]::new($false))

    $addOutput = & $wardenPath '--profile' 'prod' 'data' 'add' $WardenEntry '--class' 'secret' `
        'info=Sounding Tauri updater signing key' 'env=prod' 'until=never' '--value-file' $temporaryKeyPath
    $addExitCode = $LASTEXITCODE
    if ($addExitCode -ne 0) {
        throw "Warden could not store the signing key (exit $addExitCode); GitHub and tauri.conf.json were not changed."
    }

    # The new private key is safely held in Warden before its public half is put in the app config.
    Move-Item -LiteralPath $temporaryConfigPath -Destination $configPath -Force

    $publishOutput = & $wardenPath '--profile' 'prod' 'github' 'secret' 'set' `
        'TAURI_SIGNING_PRIVATE_KEY_SOUNDING' '--from' $WardenEntry '--repo' $Repository '--confirm' $Repository
    $publishExitCode = $LASTEXITCODE
    if ($publishExitCode -ne 0) {
        throw "Warden stored the key and updated tauri.conf.json, but could not publish the Actions secret (exit $publishExitCode). Rerun warden github secret set for entry '$WardenEntry'."
    }

    $verifyLines = Invoke-WardenCapture -Arguments @(
        '--profile', 'prod', 'github', 'secret', 'list', '--repo', $Repository
    )
    if (($verifyLines -join [Environment]::NewLine) -notmatch '(?m)^\s*TAURI_SIGNING_PRIVATE_KEY_SOUNDING\s') {
        throw 'Warden set returned, but its Actions secret listing does not include TAURI_SIGNING_PRIVATE_KEY_SOUNDING.'
    }
    $publishOutput

    Write-Output "Updater public key updated in crates/app/tauri.conf.json; private key stored at Warden entry '$WardenEntry'."
} finally {
    if (Test-Path -LiteralPath $temporaryKeyPath -PathType Leaf) {
        Remove-Item -LiteralPath $temporaryKeyPath -Force
    }
    if (Test-Path -LiteralPath $temporaryPublicPath -PathType Leaf) {
        Remove-Item -LiteralPath $temporaryPublicPath -Force
    }
    if (Test-Path -LiteralPath $temporaryConfigPath -PathType Leaf) {
        Remove-Item -LiteralPath $temporaryConfigPath -Force
    }
}
