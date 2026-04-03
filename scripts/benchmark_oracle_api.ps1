param(
  [string]$BaseUrl = "http://127.0.0.1:8080",
  [int]$Requests = 200
)

$results = @()
for ($i = 0; $i -lt $Requests; $i++) {
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  try {
    Invoke-RestMethod -Uri "$BaseUrl/oracle/prices" -Method Get | Out-Null
    $sw.Stop()
    $results += $sw.Elapsed.TotalMilliseconds
  } catch {
    $sw.Stop()
  }
}

if ($results.Count -eq 0) {
  Write-Host "No successful requests."
  exit 1
}

$sorted = $results | Sort-Object
$p50 = $sorted[[int]($sorted.Count * 0.50)]
$p95 = $sorted[[int]([Math]::Min($sorted.Count - 1, $sorted.Count * 0.95))]
$p99 = $sorted[[int]([Math]::Min($sorted.Count - 1, $sorted.Count * 0.99))]
$avg = ($results | Measure-Object -Average).Average

Write-Host "Benchmark results for $BaseUrl/oracle/prices"
Write-Host "requests: $($results.Count)/$Requests"
Write-Host ("avg_ms: {0:N2}" -f $avg)
Write-Host ("p50_ms: {0:N2}" -f $p50)
Write-Host ("p95_ms: {0:N2}" -f $p95)
Write-Host ("p99_ms: {0:N2}" -f $p99)
