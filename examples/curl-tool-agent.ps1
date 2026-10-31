# Minimal Chat Completions agent/tool loop for Sounding's AI platform.
# This example's get_order_status tool is a local mock; replace it with a real,
# allowlisted implementation before using it for an actual service.
# The API credential's application needs the `ai.chat` capability enabled.

$ErrorActionPreference = 'Stop'

$apiKeyPath = Join-Path $env:USERPROFILE 'Downloads\Sounding-api-key.txt'
if (-not (Test-Path -LiteralPath $apiKeyPath)) {
    throw "API key file not found: $apiKeyPath"
}

$apiKey = (Get-Content -LiteralPath $apiKeyPath -Raw).Trim()
if ([string]::IsNullOrWhiteSpace($apiKey)) {
    throw 'API key file is empty.'
}

$tools = @(
    @{
        type = 'function'
        function = @{
            name = 'get_order_status'
            description = 'Consulta el estado de un pedido'
            parameters = @{
                type = 'object'
                properties = @{ order_id = @{ type = 'string' } }
                required = @('order_id')
                additionalProperties = $false
            }
        }
    }
)

function Invoke-ChatCompletion([object[]] $Messages) {
    $headers = @"
Authorization: Bearer $apiKey
Content-Type: application/json
X-Operation-Id: sounding-$([guid]::NewGuid().ToString('N'))
"@
    $body = @{
        model = 'anthropic/medium'
        messages = $Messages
        tools = $tools
        tool_choice = @{ type = 'function'; function = @{ name = 'get_order_status' } }
        max_tokens = 256
    } | ConvertTo-Json -Depth 12 -Compress

    # @- makes curl.exe read Authorization from stdin, not its argument list.
    $response = $headers | curl.exe --silent --show-error `
        --request POST 'https://api.inovacc.dev/ai/v1/chat/completions' `
        --header '@-' `
        --data-raw $body
    $curlExitCode = $LASTEXITCODE
    if ($curlExitCode -ne 0) {
        throw "curl.exe exited with code $curlExitCode"
    }

    $parsed = $response | ConvertFrom-Json
    if ($parsed.error) {
        throw "API error: $($parsed.error.code) — $($parsed.error.message)"
    }
    return $parsed
}

try {
    $messages = @(
        @{ role = 'user'; content = 'Consulta el estado del pedido 123' }
    )
    $first = Invoke-ChatCompletion -Messages $messages
    $assistant = $first.choices[0].message
    $calls = @($assistant.tool_calls)
    if ($calls.Count -eq 0) {
        throw 'El modelo no devolvió ninguna llamada a herramienta.'
    }

    # Keep the assistant's requested call in the conversation, then execute only
    # the tool explicitly implemented below. Never execute arbitrary model output.
    $messages += @{
        role = 'assistant'
        content = $assistant.content
        tool_calls = $calls
    }
    foreach ($call in $calls) {
        if ($call.type -ne 'function' -or $call.function.name -ne 'get_order_status') {
            throw "Herramienta no permitida: $($call.function.name)"
        }

        $arguments = $call.function.arguments | ConvertFrom-Json
        if ([string]::IsNullOrWhiteSpace($arguments.order_id)) {
            throw 'La llamada no incluyó order_id.'
        }

        # Mock result for demonstration; this does not contact an order system.
        $toolResult = @{
            order_id = $arguments.order_id
            status = 'en camino (resultado de ejemplo)'
        } | ConvertTo-Json -Compress
        $messages += @{
            role = 'tool'
            tool_call_id = $call.id
            content = $toolResult
        }
    }

    $final = Invoke-ChatCompletion -Messages $messages
    $final.choices[0].message.content
} finally {
    $apiKey = $null
}
