# Baixa o Whisper (reconhecimento de voz) e o Piper (voz) para dentro da pasta do Jarvis.
# So baixa de sites oficiais (GitHub e Hugging Face) e NAO executa nada do que baixa.
# Texto sem acentos de proposito: o PowerShell antigo do Windows le acentos errado.

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$raiz = Split-Path -Parent $MyInvocation.MyCommand.Path
$tmp = Join-Path $env:TEMP 'jarvis_instalar'
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$cab = @{ 'User-Agent' = 'JarvisInstalador' }

function Baixar($url, $destino) {
    if (-not ($url.StartsWith('https://github.com/') -or $url.StartsWith('https://huggingface.co/'))) {
        throw "Endereco nao permitido: $url"
    }
    Write-Host "  Baixando $url"
    & curl.exe -L --fail --progress-bar -o $destino $url
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $destino)) { throw "O download falhou: $url" }
}

# Procura, nas ultimas versoes do projeto, um arquivo com este nome exato.
function EnderecoGitHub($repo, $nome) {
    $versoes = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases?per_page=20" -Headers $cab
    foreach ($v in $versoes) {
        if ($v.draft) { continue }
        $a = $v.assets | Where-Object { $_.name -eq $nome } | Select-Object -First 1
        if ($a) { return $a.browser_download_url }
    }
    throw "Nao achei o arquivo $nome em $repo"
}

function Existe($pasta, $filtro) {
    return [bool](Get-ChildItem -Path $pasta -Filter $filtro -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1)
}

try {
    Write-Host ''
    Write-Host '=== Instalando Whisper e Piper em' $raiz '==='
    Write-Host 'Precisa de internet. Leva de 5 a 20 minutos (cerca de 600 MB). Nao feche esta janela.'
    Write-Host ''

    $whisper = Join-Path $raiz 'whisper'
    $piper = Join-Path $raiz 'piper'
    New-Item -ItemType Directory -Force -Path $whisper, $piper | Out-Null

    Write-Host '[1/4] Programa do Whisper'
    if (Existe $whisper 'whisper-cli.exe') {
        Write-Host '  ja instalado, pulando.'
    } else {
        $zip = Join-Path $tmp 'whisper.zip'
        Baixar (EnderecoGitHub 'ggml-org/whisper.cpp' 'whisper-bin-x64.zip') $zip
        Expand-Archive -Path $zip -DestinationPath $whisper -Force
        if (-not (Existe $whisper 'whisper-cli.exe')) { throw 'O pacote do Whisper nao trouxe o whisper-cli.exe' }
    }

    Write-Host '[2/4] Modelo de voz do Whisper (ggml-small.bin, cerca de 470 MB)'
    $modelo = Join-Path $whisper 'ggml-small.bin'
    if ((Test-Path $modelo) -and ((Get-Item $modelo).Length -gt 400MB)) {
        Write-Host '  ja instalado, pulando.'
    } else {
        Baixar 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin' $modelo
        if ((Get-Item $modelo).Length -lt 400MB) { throw 'O modelo veio incompleto. Rode de novo.' }
    }

    Write-Host '[3/4] Programa do Piper (voz)'
    if (Existe $piper 'piper.exe') {
        Write-Host '  ja instalado, pulando.'
    } else {
        $zip = Join-Path $tmp 'piper.zip'
        Baixar (EnderecoGitHub 'rhasspy/piper' 'piper_windows_amd64.zip') $zip
        Expand-Archive -Path $zip -DestinationPath $piper -Force
        if (-not (Existe $piper 'piper.exe')) { throw 'O pacote do Piper nao trouxe o piper.exe' }
    }

    Write-Host '[4/4] Voz em portugues do Brasil (masculina: faber)'
    $base = 'https://huggingface.co/rhasspy/piper-voices/resolve/main/pt/pt_BR/faber/medium/'
    foreach ($arq in 'pt_BR-faber-medium.onnx', 'pt_BR-faber-medium.onnx.json') {
        $destino = Join-Path $piper $arq
        if ((Test-Path $destino) -and ((Get-Item $destino).Length -gt 1000)) {
            Write-Host "  $arq ja instalado, pulando."
        } else {
            Baixar ($base + $arq) $destino
        }
    }

    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    Write-Host ''
    Write-Host 'PRONTO! Agora de dois cliques em Jarvis-sempre.bat ou Jarvis-voz.bat.'
}
catch {
    Write-Host ''
    Write-Host 'DEU ERRO:' $_.Exception.Message -ForegroundColor Red
    Write-Host 'Se for o antivirus, adicione esta pasta as excecoes e rode de novo.'
    Write-Host 'Se for a internet, tente de novo. O que ja foi baixado e aproveitado.'
    Write-Host 'Se continuar, siga o passo a passo manual do README (Whisper e Piper).'
}
