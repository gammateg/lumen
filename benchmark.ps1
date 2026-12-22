param([ValidateRange(1,100)][int]$Runs=5, [ValidateSet('Treehouse-Real','Dusk')][string]$SceneName='Treehouse-Real', [switch]$Verify)
$ErrorActionPreference='Stop'
$exe=Join-Path $PSScriptRoot 'lumen.exe'
$scene=Join-Path $PSScriptRoot "examples/$SceneName.lum"
$expected=if($SceneName -eq 'Dusk'){'D0AC4AC95CA90765520B7FB166DD9279BBBEF032E97D76FFF4F242DA2A3F9938'}else{'8AEB6B3014283835C49A7973110BA8F501725331666FA3410C73351C4367EA9B'}
"$SceneName | 1920x1920 | AA 3"
$times=foreach($i in 1..$Runs){
    $out=Join-Path ([System.IO.Path]::GetTempPath()) ("lumen-"+[guid]::NewGuid().ToString()+".png")
    try {
        $elapsed=Measure-Command { & $exe render $scene $out 1920 1920 3 }
        if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $out)) { throw "Failed render $i" }
        if($Verify -and (Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash -ne $expected){throw "Different PNG from 0.5 on RTX 5060, run $i"}
        $elapsed.TotalMilliseconds
    } finally {
        if(Test-Path -LiteralPath $out){Remove-Item -LiteralPath $out}
    }
}
$sorted=@($times | Sort-Object)
$median=($sorted[[math]::Floor(($Runs-1)/2)]+$sorted[[math]::Floor($Runs/2)])/2
"Wall ms: "+(($times | ForEach-Object {[math]::Round($_,1)}) -join ' / ')
"Median ms: "+[math]::Round($median,1)
"Under 1 s: "+@($times | Where-Object {$_ -lt 1000}).Count+"/"+$Runs


if($Verify){"All PNGs identical to the reference."}
