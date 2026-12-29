<#
.SYNOPSIS
  Mide saltos de página (p95) en un libro de referencia de 5 GiB con el
  lector empaquetado, mediante Windows UI Automation.

.DESCRIPTION
  Protocolo (plan §4): 30 destinos distintos, sin visitas previas y
  distribuidos por el archivo, con el libro ya abierto y sin caché de
  aplicación para la página elegida. El reloj arranca justo antes de
  seleccionar el destino en el índice; se detiene cuando el botón
  «Destino pNNN» de la página destino responde y el indicador pasa a
  «Listo». Si un salto falla o supera 30 s, la serie se invalida.

  El libro de referencia (261 páginas: portada + p001..p260, cada una con
  su probe.js de ~1 MiB y un relleno STORE tras p130) se genera con la CLI
  de empaquetado (cargo run --release --bin pack --) a partir de una carpeta fuente ad hoc.

  Salida: resultados/lectura.csv y resultados/entorno.txt.
  Código de salida: 0 = serie válida y p95 <= 1 s; 2 = serie válida pero
  p95 > 1 s; 1 = serie invalidada o error.
#>
[CmdletBinding()]
param(
  # Ejecutar desde la raíz del repositorio: las rutas por defecto son relativas.
  [string]$ExePath = "out\rust\LectorInteractivo.exe",
  [Parameter(Mandatory = $true)][string]$BookPath,
  [string]$ResultsCsv = "resultados\lectura.csv",
  [string]$EnvTxt = "resultados\entorno.txt",
  [int]$DestinationCount = 30,
  [int]$PageCount = 260
)

Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class WinEnumM {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Auto)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll", EntryPoint="SendMessage")] public static extern IntPtr SendMessageCmd(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint dwFlags, uint dx, uint dy, uint dwData, IntPtr dwExtraInfo);
}
"@

$script:DialogHwnd = [IntPtr]::Zero
function Find-Dialog {
  $cb = [WinEnumM+EnumProc]{
    param($h, $l)
    $sc = New-Object System.Text.StringBuilder 256
    [void][WinEnumM]::GetClassName($h, $sc, 256)
    if ($sc.ToString() -eq "#32770" -and [WinEnumM]::IsWindowVisible($h)) {
      $sb = New-Object System.Text.StringBuilder 512
      [void][WinEnumM]::GetWindowText($h, $sb, 512)
      if ($sb.ToString() -match "Abrir") { $script:DialogHwnd = $h; return $false }
    }
    return $true
  }
  $script:DialogHwnd = [IntPtr]::Zero
  [void][WinEnumM]::EnumWindows($cb, [IntPtr]::Zero)
  if ($script:DialogHwnd -ne [IntPtr]::Zero) {
    return [System.Windows.Automation.AutomationElement]::FromHandle($script:DialogHwnd)
  }
  return $null
}

function Find-ByName($root, [string]$name) {
  try {
    $cond = New-Object System.Windows.Automation.PropertyCondition(
      [System.Windows.Automation.AutomationElement]::NameProperty, $name)
    return $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
  } catch {
    return $null
  }
}

$script:MainHwnd = [IntPtr]::Zero

function Invoke-Element($element) {
  try {
    $ip = $element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $ip.Invoke()
    return
  } catch {
    # Algunos botones web no exponen InvokePattern: clic en el centro del
    # elemento y, como último respaldo, foco + Enter.
    try {
      if ($script:MainHwnd -ne [IntPtr]::Zero) {
        [void][WinEnumM]::SetForegroundWindow($script:MainHwnd)
      }
      $rect = $element.Current.BoundingRectangle
      if ($rect.Width -gt 0 -and $rect.Height -gt 0) {
        [void][WinEnumM]::SetCursorPos([int]($rect.X + $rect.Width / 2), [int]($rect.Y + $rect.Height / 2))
        Start-Sleep -Milliseconds 60
        [WinEnumM]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 60
        [WinEnumM]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
        return
      }
      $element.SetFocus()
      Start-Sleep -Milliseconds 80
      $ws = New-Object -ComObject WScript.Shell
      $ws.SendKeys("{ENTER}")
    } catch {
      throw
    }
  }
}

function Wait-ForElement($root, [string]$name, [int]$timeoutSec = 20, [switch]$EnabledOnly) {
  $deadline = (Get-Date).AddSeconds($timeoutSec)
  while ((Get-Date) -lt $deadline) {
    $el = Find-ByName $root $name
    if ($el) {
      try {
        if (-not $EnabledOnly -or $el.Current.IsEnabled) { return $el }
      } catch {}
    }
    Start-Sleep -Milliseconds 60
  }
  return $null
}

function Get-ReaderProcessIds {
  $processes = @(Get-CimInstance Win32_Process)
  $ids = [Collections.Generic.HashSet[uint32]]::new()
  [void]$ids.Add([uint32]$appProcess.Id)
  do {
    $count = $ids.Count
    foreach ($process in $processes) {
      if ($ids.Contains($process.ParentProcessId)) { [void]$ids.Add($process.ProcessId) }
    }
  } while ($ids.Count -gt $count)
  return [uint32[]]@($ids)
}

function Get-MemoryBytes {
  try {
    $sum = (Get-Process -Id (Get-ReaderProcessIds) -ErrorAction SilentlyContinue |
      Measure-Object WorkingSet64 -Sum).Sum
    if ($null -eq $sum) { return 0 }
    return [long]$sum
  } catch {
    return $null
  }
}

function Get-IoReadBytes {
  try {
    $ids = Get-ReaderProcessIds
    $rows = Get-CimInstance Win32_PerfRawData_PerfProc_Process -ErrorAction Stop |
      Where-Object { $_.IDProcess -in $ids }
    $sum = ($rows | Measure-Object IOReadBytesPersec -Sum).Sum
    if ($null -eq $sum) { return $null }
    return [long]$sum
  } catch {
    return $null
  }
}

function Open-BookViaDialog($windowElement, [string]$path, $stopwatch) {
  $openButton = Wait-ForElement $windowElement "Abrir libro" 15
  if (-not $openButton) { throw "No se encontró el botón Abrir libro" }
  Invoke-Element $openButton

  $dialog = $null
  $deadline = (Get-Date).AddSeconds(30)
  while ((Get-Date) -lt $deadline -and -not $dialog) {
    $dialog = Find-Dialog
    if (-not $dialog) { Start-Sleep -Milliseconds 250 }
  }
  if (-not $dialog) { throw "No apareció el diálogo de apertura" }

  $all = $dialog.FindAll(
    [System.Windows.Automation.TreeScope]::Descendants,
    [System.Windows.Automation.Condition]::TrueCondition)
  $edit = $null
  foreach ($el in $all) {
    try {
      if ($el.Current.ClassName -eq "Edit" -and $el.Current.AutomationId -eq "1148") { $edit = $el; break }
    } catch {}
  }
  if (-not $edit) { throw "No se encontró el campo de nombre de archivo" }

  $win32Path = $path -replace "/", "\"
  [void][WinEnumM]::SetForegroundWindow([IntPtr]$dialog.Current.NativeWindowHandle)
  Set-Clipboard -Value $win32Path
  $ws = New-Object -ComObject WScript.Shell
  $written = $false
  for ($attempt = 0; $attempt -lt 3 -and -not $written; $attempt++) {
    try { $edit.SetFocus() } catch {}
    Start-Sleep -Milliseconds 200
    try {
      $erect = $edit.Current.BoundingRectangle
      if ($erect.Width -gt 0 -and $erect.Height -gt 0) {
        [void][WinEnumM]::SetCursorPos([int]($erect.X + $erect.Width / 2), [int]($erect.Y + $erect.Height / 2))
        Start-Sleep -Milliseconds 80
        [WinEnumM]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 60
        [WinEnumM]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
      }
    } catch {}
    Start-Sleep -Milliseconds 250
    Write-Host "diálogo intento $attempt foco=$($edit.Current.HasKeyboardFocus)"
    $ws.SendKeys("^a")
    Start-Sleep -Milliseconds 150
    $ws.SendKeys("^v")
    Start-Sleep -Milliseconds 400
    try { $written = ($edit.Current.Name -eq $win32Path) } catch {}
    if (-not $written) {
      $ws.SendKeys($win32Path)
      Start-Sleep -Milliseconds 400
      try { $written = ($edit.Current.Name -eq $win32Path) } catch {}
    }
  }
  if (-not $written) { throw "No se pudo escribir la ruta del libro en el diálogo" }

  if ($stopwatch) { $stopwatch.Start() }
  $all = $dialog.FindAll(
    [System.Windows.Automation.TreeScope]::Descendants,
    [System.Windows.Automation.Condition]::TrueCondition)
  foreach ($el in $all) {
    try {
      if ($el.Current.ClassName -eq "Button" -and $el.Current.Name -match "Abrir") {
        $bh = [IntPtr]$el.Current.NativeWindowHandle
        if ($bh -ne [IntPtr]::Zero) {
          [void][WinEnumM]::SendMessageCmd($bh, 0x00F5, [IntPtr]::Zero, [IntPtr]::Zero)
        }
        break
      }
    } catch {}
  }
  $deadline = (Get-Date).AddSeconds(20)
  while ((Get-Date) -lt $deadline -and (Find-Dialog)) {
    Start-Sleep -Milliseconds 300
  }
  if (Find-Dialog) { throw "El diálogo de apertura sigue abierto" }
}

# ---- Entorno (resultados/entorno.txt) ----
$exeFull = (Resolve-Path $ExePath).Path
$bookFull = (Resolve-Path $BookPath).Path
$cs = Get-CimInstance Win32_ComputerSystem
$os = Get-CimInstance Win32_OperatingSystem
$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
$disks = Get-PhysicalDisk -ErrorAction SilentlyContinue | Select-Object -First 1
$envLines = @(
  "Equipo: $env:COMPUTERNAME ($($cs.Model))",
  "CPU: $cpu",
  "RAM: $([Math]::Round($cs.TotalPhysicalMemory / 1GB)) GB",
  "Windows: $($os.Caption) build $($os.BuildNumber)",
  "Disco: $($disks.FriendlyName) ($($disks.MediaType))",
  "Aplicación: $exeFull (versión $((Get-Item $exeFull).VersionInfo.ProductVersion))",
  "Libro de referencia: $bookFull ($((Get-Item $bookFull).Length) bytes)",
  "Destinos: $DestinationCount de $PageCount páginas, sin visitas previas, excluida la inicial"
)
$envDir = Split-Path $EnvTxt -Parent
if ($envDir -and -not (Test-Path $envDir)) { New-Item -ItemType Directory -Force $envDir | Out-Null }
$envLines | Set-Content -Path $EnvTxt -Encoding utf8

$destinations = @()
for ($i = 0; $i -lt $DestinationCount; $i++) {
  $n = [int][Math]::Round((($i + 0.5) * $PageCount) / $DestinationCount)
  if ($n -lt 1) { $n = 1 }
  if ($destinations -notcontains $n) { $destinations += $n }
}

$rows = New-Object System.Collections.ArrayList
$seriesValid = $true
$appProcess = $null

function Write-Rows {
  $lines = @("destino,duracion_ms,resultado,memoria_trabajo_bytes,bytes_leidos")
  foreach ($r in $rows) { $lines += $r }
  $csvDir = Split-Path $ResultsCsv -Parent
  if ($csvDir -and -not (Test-Path $csvDir)) { New-Item -ItemType Directory -Force $csvDir | Out-Null }
  $lines | Set-Content -Path $ResultsCsv -Encoding utf8
}

try {
  # Sin este flag Chromium no genera el árbol de accesibilidad web y UIA
  # no ve los controles del lector ni de las páginas del libro. El
  # user-data-dir temporal garantiza una sesión limpia: sin progreso
  # anterior (arranca en la portada) y sin caché de aplicación previa.
  $measureUserData = Join-Path ([System.IO.Path]::GetTempPath()) ("lector-medicion-" + [guid]::NewGuid().ToString("N"))
  $appProcess = Start-Process -FilePath $exeFull -ArgumentList @("--force-renderer-accessibility", "--user-data-dir=$measureUserData") -PassThru
  $deadline = (Get-Date).AddSeconds(30)
  $mainHandle = [IntPtr]::Zero
  while ((Get-Date) -lt $deadline -and $mainHandle -eq [IntPtr]::Zero) {
    $appProcess.Refresh()
    $mainHandle = $appProcess.MainWindowHandle
    if ($mainHandle -eq [IntPtr]::Zero) { Start-Sleep -Milliseconds 250 }
  }
  if ($mainHandle -eq [IntPtr]::Zero) { throw "No apareció la ventana principal" }
  $script:MainHwnd = $mainHandle
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($mainHandle)

  $openWatch = [System.Diagnostics.Stopwatch]::new()
  Open-BookViaDialog $window $bookFull $openWatch
  $readyButton = $null
  $readyDeadline = (Get-Date).AddSeconds(30)
  while ((Get-Date) -lt $readyDeadline -and -not $readyButton) {
    $allNow = $window.FindAll(
      [System.Windows.Automation.TreeScope]::Descendants,
      [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($candidate in $allNow) {
      try {
        if ($candidate.Current.Name -like "Destino *" -and $candidate.Current.IsEnabled) {
          $readyButton = $candidate
          break
        }
      } catch {}
    }
    if (-not $readyButton) { Start-Sleep -Milliseconds 80 }
  }
  $openWatch.Stop()
  if (-not $readyButton) { throw "La primera página no terminó de cargar (sin botón Destino)" }
  Add-Content -Path $EnvTxt -Value "Apertura inicial (confirmación en diálogo -> portada lista): $($openWatch.ElapsedMilliseconds) ms"
  Write-Host "Apertura inicial: $($openWatch.ElapsedMilliseconds) ms"

  foreach ($n in $destinations) {
    $pageId = "p" + $n.ToString("000")
    $title = "Página $n"
    $memBefore = Get-MemoryBytes
    $ioBefore = Get-IoReadBytes

    if (-not (Find-ByName $window "Ocultar índice")) {
      $indexButton = Wait-ForElement $window "Mostrar índice" 15
      if (-not $indexButton) {
        $stillHidden = Find-ByName $window "Ocultar índice"
        if (-not $stillHidden) { throw "Sin botón Mostrar índice para $pageId" }
      } else {
        Invoke-Element $indexButton
      }
    }
    $item = Wait-ForElement $window $title 15 -EnabledOnly
    if (-not $item) { throw "Sin entrada de índice «$title»" }

    $sw = [System.Diagnostics.Stopwatch]::new()
    $sw.Start()
    Invoke-Element $item
    $destButtonName = "Destino $pageId"
    $done = $false
    $failure = $null
    while ($sw.Elapsed.TotalSeconds -lt 30 -and -not $done) {
      if (Find-ByName $window "Listo") { $done = $true; break }
      $btn = Find-ByName $window $destButtonName
      if ($btn) {
        try {
          if ($btn.Current.IsEnabled) { Invoke-Element $btn }
        } catch {}
      }
      Start-Sleep -Milliseconds 60
    }
    $sw.Stop()
    $memAfter = Get-MemoryBytes
    $ioAfter = Get-IoReadBytes
    $deltaBytes = ""
    if ($null -ne $ioBefore -and $null -ne $ioAfter) { $deltaBytes = [long]($ioAfter - $ioBefore) }
    $duration = [long]$sw.ElapsedMilliseconds
    if ($done) {
      [void]$rows.Add("$pageId,$duration,OK,$memAfter,$deltaBytes")
      Write-Host "$pageId OK ${duration} ms"
    } else {
      $failure = "sin Listo en 30 s"
      [void]$rows.Add("$pageId,$duration,FAIL,$memAfter,$deltaBytes")
      Write-Host "$pageId FAIL ($failure)"
      $seriesValid = $false
      break
    }
  }
} catch {
  Write-Host "ERROR (línea $($_.InvocationInfo.ScriptLineNumber)): $($_.Exception.Message)"
  Write-Host $_.ScriptStackTrace
  $seriesValid = $false
} finally {
  Write-Rows
  if ($appProcess) {
    try { Stop-Process -Id $appProcess.Id -Force -ErrorAction SilentlyContinue } catch {}
  }
  if ($measureUserData) {
    Start-Sleep -Milliseconds 500
    Remove-Item -LiteralPath $measureUserData -Recurse -Force -ErrorAction SilentlyContinue
  }
}

if (-not $seriesValid -or $rows.Count -lt $DestinationCount) {
  Add-Content -Path $EnvTxt -Value "Serie: INVALIDADA ($($rows.Count)/$DestinationCount saltos válidos)"
  Write-Host "Serie invalidada: $($rows.Count)/$DestinationCount saltos"
  exit 1
}

$times = @()
foreach ($line in $rows) {
  $parts = $line.Split(",")
  if ($parts[2] -eq "OK") { $times += [long]$parts[1] }
}
$times = $times | Sort-Object
$p95 = $times[28]
Add-Content -Path $EnvTxt -Value "p95 (valor 29 de 30): $p95 ms"
Write-Host "p95: $p95 ms (mínimo $($times[0]), mediana $($times[14]), máximo $($times[-1]))"
if ($p95 -le 1000) {
  Add-Content -Path $EnvTxt -Value "Resultado: p95 <= 1000 ms (objetivo cumplido)"
  exit 0
} else {
  Add-Content -Path $EnvTxt -Value "Resultado: p95 > 1000 ms (objetivo NO cumplido; atribuir a lectura/render/arranque)"
  exit 2
}
