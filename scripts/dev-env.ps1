param (
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$Command
)

& 'C:\Program Files\Microsoft Visual Studio\18\Community\Common7\Tools\Launch-VsDevShell.ps1' -Arch amd64 | Out-Null
$env:PATH = "C:\Users\mice\.windows_sdk\headers\c\bin\10.0.26100.0\x64;" + $env:PATH
$env:LIB += ";C:\Users\mice\.windows_sdk\x64\c\um\x64;C:\Users\mice\.windows_sdk\x64\c\ucrt\x64"
$env:INCLUDE += ";C:\Users\mice\.windows_sdk\headers\c\Include\10.0.26100.0\ucrt;C:\Users\mice\.windows_sdk\headers\c\Include\10.0.26100.0\um;C:\Users\mice\.windows_sdk\headers\c\Include\10.0.26100.0\shared;C:\Users\mice\.windows_sdk\headers\c\Include\10.0.26100.0\winrt"

if ($Command -and $Command.Count -gt 0) {
    $cmdString = $Command -join " "
    Invoke-Expression $cmdString
}
