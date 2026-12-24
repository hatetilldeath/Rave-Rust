param([switch]$Delay,[switch]$Url)
$ErrorActionPreference='Stop'
$dir=$PSScriptRoot
$exe=Join-Path $dir 'Rave-Rust.exe'
if (!(Test-Path -LiteralPath $exe)){throw 'Build first'}
$log=Join-Path $dir ('run-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + $(if($Url){'-url'}elseif($Delay){'-delay'}else{'-direct'}))
$null=New-Item -ItemType Directory -Path $log
$inv=Join-Path $log 'ephemeral-invites.txt'
$ginv=Join-Path $log 'ephemeral-guest.txt'
function EphemeralPort($address){
 $l=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Parse($address),0)
 try {$l.Start();return $l.LocalEndpoint.Port} finally {$l.Stop()}
}
$port=EphemeralPort '127.0.0.1'
$server=$null;$hostp=$null;$guestp=$null;$probe=$null;$proxy=$null;$mediaServer=$null;$samples=@();$timer=[Diagnostics.Stopwatch]::StartNew()
function Launch($label,[string[]]$argv){
 $p=Start-Process -FilePath $exe -WorkingDirectory $dir -WindowStyle Hidden -PassThru -ArgumentList $argv -RedirectStandardOutput (Join-Path $log "$label.out.txt") -RedirectStandardError (Join-Path $log "$label.err.txt")
 # Acquire the process handle while it is alive; Windows PowerShell can otherwise lose ExitCode.
 $null=$p.Handle
 return $p
}
try {
 $server=Launch 'server' @('--test-server',"127.0.0.1:$port",('"' + $inv + '"'))
 $deadline=(Get-Date).AddSeconds(8)
 while(!(Test-Path -LiteralPath $inv)){if($server.HasExited -or (Get-Date)-gt $deadline){throw 'Server did not start'};Start-Sleep -Milliseconds 100}
 $invarg='"'+$inv+'"';$garg=$invarg;$mode='guest';$mediaarg='test-pattern.mp4';if($Url){$mp=EphemeralPort '127.0.0.1';$mediaServer=Launch 'media' @('--test-media',"127.0.0.1:$mp",'test-pattern.mp4');$deadline=(Get-Date).AddSeconds(5);while((Get-Content -LiteralPath (Join-Path $log 'media.out.txt') -ErrorAction SilentlyContinue) -notmatch 'media test ready'){if($mediaServer.HasExited -or (Get-Date)-gt $deadline){throw 'Media server did not start'};Start-Sleep -Milliseconds 100};$mediaarg="http://127.0.0.1:$mp/sample.mp4";}
 if($Delay){
  $pp=EphemeralPort '127.0.0.2'
  $proxy=Launch 'proxy' @('--test-proxy',"127.0.0.2:$pp","127.0.0.1:$port",'40','20','4000')
  $deadline=(Get-Date).AddSeconds(5)
  while((Get-Content -LiteralPath (Join-Path $log 'proxy.out.txt') -ErrorAction SilentlyContinue) -notmatch 'netlab ready'){if($proxy.HasExited -or (Get-Date)-gt $deadline){throw 'Delay proxy did not start'};Start-Sleep -Milliseconds 100}
  $lines=Get-Content -LiteralPath $inv
  $lines[1]=$lines[1].Replace("rave-rust://join/127.0.0.1:$port/","rave-rust://join/127.0.0.2:$pp/")
  [IO.File]::WriteAllLines($ginv,$lines,[Text.UTF8Encoding]::new($false))
  $garg='"'+$ginv+'"';$mode='proxyguest'
 }
 $hostp=Launch 'host' @('--automation','host',$invarg,$mediaarg)
 Start-Sleep -Milliseconds 800
 $guestp=Launch 'guest' @('--automation',$mode,$garg,$mediaarg)
 Start-Sleep -Milliseconds 1300
 $probe=Launch 'probe' @('--security',$invarg,$mediaarg)
 $deadline=(Get-Date).AddSeconds(37)
 while((!$hostp.HasExited -or !$guestp.HasExited -or !$probe.HasExited) -and (Get-Date) -lt $deadline){
   foreach($v in @(@('server',$server),@('host',$hostp),@('guest',$guestp),@('proxy',$proxy),@('media',$mediaServer))){
    $p=$v[1];if($null -ne $p -and !$p.HasExited){$p.Refresh();$samples+=[pscustomobject]@{role=$v[0];elapsed_ms=$timer.ElapsedMilliseconds;resident_bytes=$p.WorkingSet64;private_commit_bytes=$p.PrivateMemorySize64;cpu_seconds=$p.TotalProcessorTime.TotalSeconds}}
   };Start-Sleep -Milliseconds 200
 }
 if($samples.Count){$samples|Export-Csv -NoTypeInformation -Path (Join-Path $log 'memory.csv')}
 foreach($name in @('server','host','guest','probe','proxy','media')){foreach($ext in @('out','err')){$f=Join-Path $log "$name.$ext.txt";if(Test-Path -LiteralPath $f){Get-Content -LiteralPath $f}}}
 foreach($p in @($hostp,$guestp,$probe)){
   if(!$p.HasExited){throw "Smoke timed out: process $($p.Id)"}
   $p.WaitForExit()
   if($null -eq $p.ExitCode -or $p.ExitCode -ne 0){throw "Smoke failed: process $($p.Id), exit=$($p.ExitCode)"}
 }
 "PASS network run (delay=$Delay): $log"
} finally {
 foreach($p in @($hostp,$guestp,$probe,$proxy,$mediaServer,$server)){if($null -ne $p -and !$p.HasExited){$p.Kill();$p.WaitForExit()}}
 foreach($f in @($inv,$ginv)){if(Test-Path -LiteralPath $f){Remove-Item -LiteralPath $f -Force}}
}
