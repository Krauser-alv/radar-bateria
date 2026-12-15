param(
    [ValidateRange(0,600)][int]$WarmupSeconds=60,
    [ValidateRange(1,1800)][int]$Seconds=300,
    [ValidateRange(1,30)][int]$SampleSeconds=5,
    [Parameter(Mandatory)][int]$VoltPid,
    [Parameter(Mandatory)][string]$Scenario,
    [Parameter(Mandatory)][string]$Destination,
    [scriptblock]$Observe,
    [string]$ExpectedState,
    [scriptblock]$RestoreState,
    [switch]$Gpu
)
$ErrorActionPreference='Stop'
if(-not ('VoltProcessTree' -as [type])){
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

public static class VoltProcessTree {
    [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
    struct Entry {
        public uint Size, Usage, Process;
        public IntPtr DefaultHeap;
        public uint Module, Threads, Parent;
        public int Priority;
        public uint Flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst=260)] public string Name;
    }
    [DllImport("kernel32.dll", SetLastError=true)]
    static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint process);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool Process32FirstW(IntPtr snapshot, ref Entry entry);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool Process32NextW(IntPtr snapshot, ref Entry entry);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("user32.dll")] public static extern uint GetGuiResources(IntPtr process, uint flags);
    public static Dictionary<int,List<int>> Children() {
        var result = new Dictionary<int,List<int>>();
        IntPtr snapshot = CreateToolhelp32Snapshot(2,0);
        if (snapshot == new IntPtr(-1)) throw new System.ComponentModel.Win32Exception();
        try {
            var entry = new Entry { Size=(uint)Marshal.SizeOf(typeof(Entry)) };
            for(bool valid=Process32FirstW(snapshot,ref entry);valid;valid=Process32NextW(snapshot,ref entry)){
                List<int> children;
                if (!result.TryGetValue((int)entry.Parent,out children)) {
                    children = new List<int>();
                    result.Add((int)entry.Parent,children);
                }
                children.Add((int)entry.Process);
            }
            return result;
        } finally {CloseHandle(snapshot);}
    }
}
'@
}
function Get-Tree {
    $index=[VoltProcessTree]::Children()
    $ids=[System.Collections.Generic.HashSet[int]]::new()
    $pending=[System.Collections.Generic.Queue[int]]::new()
    $pending.Enqueue($VoltPid)
    while($pending.Count) {
        $p=$pending.Dequeue()
        if($ids.Add($p) -and $index.ContainsKey($p)){foreach($child in $index[$p]){$pending.Enqueue($child)}}
    }
    Get-Process -Id @($ids) -ErrorAction SilentlyContinue
}
if($WarmupSeconds -and $Observe -and $ExpectedState -and $RestoreState){
    $warmup=[Diagnostics.Stopwatch]::StartNew()
    $restores=0
    while($warmup.Elapsed.TotalSeconds -lt $WarmupSeconds){
        if((& $Observe) -ne $ExpectedState){
            if(++$restores -gt 3){throw "No se pudo mantener el estado $ExpectedState durante el calentamiento."}
            & $RestoreState | Out-Null
            $warmup.Restart()
        }
        Start-Sleep -Seconds 1
    }
}elseif($WarmupSeconds){
    Start-Sleep -Seconds $WarmupSeconds
}
$measurementStart=[DateTime]::UtcNow
$timer=[Diagnostics.Stopwatch]::StartNew()
$previous=@{}
$prevTime=0.0
$sample=[System.Collections.Generic.List[object]]::new()
do {
    $tree=@(Get-Tree)
    if(-not ($tree | Where-Object Id -EQ $VoltPid)){throw 'Volt se cerró durante la medición.'}
    $time=$timer.Elapsed.TotalSeconds
    $cpu=$null
    if($previous.Count) {
        $delta=0.0
        foreach($process in $tree){
            $key=$process.Id
            $cpuSeconds=[double]$process.CPU
            if($previous.ContainsKey($key)){$delta+=[math]::Max(0,$cpuSeconds-$previous[$key])}
            else{$delta+=$cpuSeconds}
        }
        $cpu=100*$delta/([math]::Max(0.001,$time-$prevTime)*[Environment]::ProcessorCount)
    }
    $handles=0
    $gdi=0
    $user=0
    $resourceErrors=0
    foreach($process in $tree){
        try {
            $handles+=$process.HandleCount
            $gdi+=[VoltProcessTree]::GetGuiResources($process.Handle,0)
            $user+=[VoltProcessTree]::GetGuiResources($process.Handle,1)
        } catch { $resourceErrors++ }
    }
    $gpuDedicated=$null
    $gpuShared=$null
    if($Gpu){
        try {
            $gpuCounters=(Get-Counter -Counter '\GPU Process Memory(*)\Dedicated Usage','\GPU Process Memory(*)\Shared Usage' -ErrorAction Stop).CounterSamples
            $appCounters=@($gpuCounters | Where-Object {
                $_.InstanceName -match '^pid_(\d+)_' -and [int]$Matches[1] -in $tree.Id
            })
            $gpuDedicated=[math]::Round((($appCounters | Where-Object Path -Like '*\dedicated usage' | Measure-Object CookedValue -Sum).Sum/1MB),2)
            $gpuShared=[math]::Round((($appCounters | Where-Object Path -Like '*\shared usage' | Measure-Object CookedValue -Sum).Sum/1MB),2)
        } catch { Write-Verbose "Contadores de GPU no disponibles: $($_.Exception.Message)" }
    }
    $windowState=if($Observe){& $Observe}else{$null}
    $sample.Add([pscustomobject]@{
        Seconds=[Math]::Round($time,2)
        ProcessCount=$tree.Count
        WebView2Count=@($tree | Where-Object ProcessName -EQ 'msedgewebview2').Count
        PrivateMiB=[math]::Round((($tree | Measure-Object PrivateMemorySize64 -Sum).Sum/1MB),2)
        CpuPct=if ($null -ne $cpu){[Math]::Round($cpu,4)}else{$null}
        HandleCount=$handles
        GdiObjects=$gdi
        UserObjects=$user
        GpuDedicatedMiB=$gpuDedicated
        GpuSharedMiB=$gpuShared
        ResourceErrors=$resourceErrors
        WindowState=$windowState
    })
    if($ExpectedState -and $windowState -ne $ExpectedState){break}
    $previous=@{}
    foreach($process in $tree){$previous[$process.Id]=[double]$process.CPU}
    $prevTime=$time
    if($time -lt $Seconds){Start-Sleep -Milliseconds ([Math]::Max(10,[Math]::Min($SampleSeconds,$Seconds-$time)*1000))}
} while($time -lt $Seconds)
$summary=[pscustomobject]@{
    Scenario=$Scenario
    Utc=[DateTime]::UtcNow.ToString('o')
    MeasurementStartUtc=$measurementStart.ToString('o')
    OS=[Environment]::OSVersion.VersionString
    Cpu=$env:PROCESSOR_IDENTIFIER
    LogicalProcessors=[Environment]::ProcessorCount
    Pid=$VoltPid
    WarmupSeconds=$WarmupSeconds
    Duration=$sample[-1].Seconds
    AvgCpuPct=[math]::Round((($sample | Where-Object {$null -ne $_.CpuPct} | Measure-Object CpuPct -Average).Average),4)
    AvgPrivateMiB=[math]::Round((($sample | Measure-Object PrivateMiB -Average).Average),2)
    PeakPrivateMiB=($sample | Measure-Object PrivateMiB -Maximum).Maximum
    Samples=@($sample.ToArray())
}
$summary | ConvertTo-Json -Depth 3 | Set-Content -Encoding UTF8 -LiteralPath $Destination
$summary | Select-Object Scenario,OS,Cpu,Duration,AvgCpuPct,AvgPrivateMiB,PeakPrivateMiB
