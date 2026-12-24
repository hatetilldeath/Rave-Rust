$ErrorActionPreference='Stop'
$dir=$PSScriptRoot
$exe=Join-Path $dir 'Rave-Rust.exe'

if (!(Test-Path -LiteralPath $exe)){throw 'Build first'}

$log=Join-Path $dir ('run-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null=New-Item -ItemType Directory -Path $log
$inv=Join-Path $log 'ephemeral-invites.txt'
$l=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0);$l.Start();$port=$l.LocalEndpoint.Port;$l.Stop()
$server=$null;$hostp=$null;$guestp=$null;$probe=$null;$samples=@();$timer=[Diagnostics.Stopwatch]::StartNew()
function Launch($label,[string[]]$argv){
 Start-Process -FilePath $exe -WorkingDirectory $dir -WindowStyle Hidden -PassThru -ArgumentList $argv -RedirectStandardOutput (Join-Path $log "$label.out.txt") -RedirectStandardError (Join-Path $log "$label.err.txt")
}
try {
 $server=Launch 'server' @('--test-server',"127.0.0.1:$port" ,('"' + $inv + '"'))
 $deadline=(Get-Date).AddSeconds(8)
 while(!(Test-Path -LiteralPath $inv)){if($server.HasExited -or (Get-Date)-gt $deadline){throw 'Server did not start'};Start-Sleep -Milliseconds 100}
 $invarg='"'+$inv+'"'
 $hostp=Launch 'host' @('--automation','host',$invarg,'test-pattern.mp4')
 Start-Sleep -Milliseconds 900
 $guestp=Launch 'guest' @('--automation','guest',$invarg,'test-pattern.mp4')
 Start-Sleep -Milliseconds 1200
 $probe=Launch 'probe' @('--security',$invarg,'test-pattern.mp4')
 $deadline=(Get-Date).AddSeconds(37)
 while((!$hostp.HasExited -or !$guestp.HasExited -or !$probe.HasExited) -and (Get-Date) -lt $deadline){
   foreach($v in @(@('server',$server),@('host',$hostp),@('guest',$guestp))){
    $p=$v[1];if(!$p.HasExited){$p.Refresh();$samples+=[pscustomobject]@{role=$v[0];elapsed_ms=$timer.ElapsedMilliseconds;resident_bytes=$p.WorkingSet64;private_commit_bytes=$p.PrivateMemorySize64;cpu_seconds=$p.TotalProcessorTime.TotalSeconds}}
   };Start-Sleep -Milliseconds 200
 }
 if($samples.Count){$samples|Export-Csv -NoTypeInformation -Path (Join-Path $log 'memory.csv')}
 foreach($name in @('server','host','guest','probe')){Get-Content -LiteralPath (Join-Path $log "$name.out.txt");Get-Content -LiteralPath (Join-Path $log "$name.err.txt")}
 foreach($p in @($hostp,$guestp,$probe)){if(!$p.HasExited -or $p.ExitCode -ne 0){throw "Smoke failed: process $($p.Id)"}}
 "PASS three-process network run: $log"
} finally {
 foreach($p in @($hostp,$guestp,$probe,$server)){if($null -ne $p -and !$p.HasExited){$p.Kill();$p.WaitForExit()}}
 if(Test-Path -LiteralPath $inv){Remove-Item -LiteralPath $inv -Force}
}
