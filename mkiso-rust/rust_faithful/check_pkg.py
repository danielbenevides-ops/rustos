import tarfile
import zstd
import io

with open('testpkg-1.0_1.x86_64.xbps', 'rb') as f:
    data = f.read()
print('File size:', len(data))
print('First 4 bytes:', data[:4].hex())
# Try to decompress
try:
    decomp = zstd.decompress(data)
    print('Decompressed size:', len(decomp))
    # Try to read tar
    tar = tarfile.open(fileobj=io.BytesIO(decomp))
    for member in tar.getmembers():
        print('  ', member.name, member.size)
    # Extract props.plist
    try:
        props = tar.extractfile('./props.plist')
        if props:
            content = props.read()
            print('props.plist:')
            print(content.decode('utf-8'))
    except:
        print('props.plist not found')
except Exception as e:
    print('Error:', e)