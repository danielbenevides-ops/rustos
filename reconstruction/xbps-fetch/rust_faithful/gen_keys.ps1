Add-Type -AssemblyName System.Security
$key = [System.Security.Cryptography.Ed25519]::Create()
$pubKey = $key.ExportParameters($false).PublicKey
$privKey = $key.ExportParameters($true).PrivateKey
$pubB64 = [Convert]::ToBase64String($pubKey)
$privB64 = [Convert]::ToBase64String($privKey)
$pubPem = "-----BEGIN PUBLIC KEY-----\n$pubB64\n-----END PUBLIC KEY-----"
$privPem = "-----BEGIN PRIVATE KEY-----\n$privB64\n-----END PRIVATE KEY-----"
$pubPem | Out-File -FilePath test_fixture\ed25519.pub -Encoding ascii
$privPem | Out-File -FilePath test_fixture\ed25519.priv -Encoding ascii
Write-Host 'Keys generated'