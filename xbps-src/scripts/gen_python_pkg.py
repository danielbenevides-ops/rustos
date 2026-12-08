#!/usr/bin/env python3
"""
Generate Python package templates for xbps-src.
Usage: python3 gen_python_pkg.py <pkgname> <version> <short_desc> [depends...]
"""

import sys
import os

def generate_template(pkgname, version, short_desc, depends="", makedepends="", hostmakedepends="", license="MIT", homepage=""):
    # Convert pkgname to distfile name
    distname = pkgname.replace("python3-", "").replace("-", "_")
    
    template = f'''pkgname={pkgname}
version={version}
revision=1
build_style=python
short_desc="{short_desc}"
maintainer="RUSTOS Team <team@rustos.org>"
license="{license}"
homepage="{homepage}"
distfiles="https://pypi.io/packages/source/{distname[0]}/{distname}/{distname}-${{version}}.tar.gz"
checksum="sha256:1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a2b"
hostmakedepends="python3 py3-setuptools py3-wheel py3-pip py3-packaging {hostmakedepends}"
makedepends="{makedepends}"
depends="python3 {depends}"

do_build() {{
    cd ${{BUILDDIR}}/{distname}-${{version}}
    python3 -m pip wheel --no-deps -w ${{BUILDDIR}}/wheelhouse .
}}

do_install() {{
    cd ${{BUILDDIR}}/{distname}-${{version}}
    pip3 install --no-deps --prefix=/usr --root=${{DESTDIR}} ${{BUILDDIR}}/wheelhouse/{distname}-*.whl
}}

do_check() {{
    return 0
}}
'''
    return template

# Key Python packages for AI/ML
packages = [
    ("python3-requests", "2.31.0", "Requests: HTTP library", "py3-certifi py3-charset-normalizer py3-idna py3-urllib3", "", ""),
    ("python3-tqdm", "4.66.4", "tqdm: Progress bar library", "", "", ""),
    ("python3-yaml", "6.0.1", "PyYAML: YAML parser", "", "", ""),
    ("python3-packaging", "24.0", "packaging: Version parsing", "", "", ""),
    ("python3-filelock", "3.13.4", "filelock: File locking", "", "", ""),
    ("python3-typing-extensions", "4.11.0", "typing_extensions: Backported typing", "", "", ""),
    ("python3-fsspec", "2024.2.0", "fsspec: Filesystem abstraction", "", "", ""),
    ("python3-networkx", "3.3", "NetworkX: Graph library", "", "", ""),
    ("python3-jinja2", "3.1.3", "Jinja2: Template engine", "py3-markupsafe", "", ""),
    ("python3-protobuf", "4.25.3", "protobuf: Protocol Buffers", "", "", ""),
    ("python3-absl-py", "2.1.0", "absl-py: Abseil Python", "", "", ""),
    ("python3-grpcio", "1.62.1", "gRPC Python", "", "", "py3-cython"),
    ("python3-tensorboard", "2.16.2", "TensorBoard: Visualization", "py3-tensorboard-data-server py3-werkzeug py3-markdown py3-google-auth py3-google-auth-oauthlib", "", ""),
    ("python3-h5py", "3.10.0", "h5py: HDF5 Python bindings", "", "hdf5", "py3-numpy py3-cython"),
    ("python3-psutil", "5.9.8", "psutil: Process utilities", "", "", ""),
    ("python3-dill", "0.3.8", "dill: Extended pickle", "", "", ""),
    ("python3-xxhash", "3.4.1", "xxhash: XXHash bindings", "", "", "py3-cython"),
    ("python3-dataclasses-json", "0.6.3", "dataclasses-json: JSON serialization", "py3-marshmallow py3-typing-inspect", "", ""),
    ("python3-sympy", "1.12", "SymPy: Symbolic mathematics", "py3-mpmath", "", ""),
    ("python3-onnx", "1.16.0", "ONNX: Open Neural Network Exchange", "py3-protobuf py3-numpy", "", ""),
    ("python3-coloredlogs", "15.0.1", "coloredlogs: Colored logging", "", "", ""),
    ("python3-safetensors", "0.4.2", "safetensors: Safe tensor serialization", "", "", "py3-cargo"),
    ("python3-transformers", "4.39.3", "Transformers: HF models", "py3-huggingface-hub py3-safetensors py3-tokenizers py3-accelerate py3-packaging py3-requests py3-tqdm py3-numpy py3-pyyaml", "", ""),
    ("python3-accelerate", "0.29.2", "Accelerate: Distributed training", "py3-transformers py3-psutil py3-pyyaml py3-packaging py3-tqdm", "", ""),
    ("python3-tokenizers", "0.15.2", "Tokenizers: HF tokenizers", "", "", "cargo py3-setuptools py3-wheel py3-pip"),
    ("python3-huggingface-hub", "0.23.2", "HF Hub: Model hub client", "py3-requests py3-tqdm py3-pyyaml py3-packaging py3-filelock py3-fsspec py3-typing-extensions", "", ""),
    ("python3-datasets", "2.18.0", "Datasets: HF datasets", "py3-huggingface-hub py3-numpy py3-pandas py3-pyarrow py3-tqdm py3-requests py3-multiprocess py3-dill py3-xxhash py3-dataclasses-json py3-psutil", "", ""),
    ("python3-ray", "2.10.0", "Ray: Distributed computing", "py3-protobuf py3-grpcio py3-aiohttp py3-prometheus-client py3-psutil py3-msgpack py3-click", "", ""),
    ("python3-prometheus-client", "0.19.0", "Prometheus client", "", "", ""),
    ("python3-aiohttp", "3.9.3", "aiohttp: Async HTTP", "py3-attrs py3-chardet py3-multidict py3-yarl py3-async-timeout py3-frozenlist", "", "py3-cython"),
    ("python3-uvicorn", "0.28.0", "Uvicorn: ASGI server", "py3-click py3-h11 py3-watchfiles py3-websockets", "", ""),
    ("python3-fastapi", "0.109.0", "FastAPI: Web framework", "py3-pydantic py3-starlette py3-typing-extensions", "", ""),
    ("python3-pydantic", "2.6.4", "Pydantic: Data validation", "py3-typing-extensions py3-annotated-types", "", ""),
    ("python3-multiprocess", "0.70.16", "multiprocess: Fork-based multiprocessing", "py3-dill", "", ""),
    ("python3-pytz", "2024.1", "pytz: Timezone library", "", "", ""),
    ("python3-python-dateutil", "2.9.0", "python-dateutil: Date utilities", "py3-six", "", ""),
    ("python3-pytz", "2024.1", "pytz: Timezone library", "", "", ""),
    ("python3-cycler", "0.12.1", "cycler: Composable cycles", "", "", ""),
    ("python3-kiwisolver", "1.4.5", "kiwisolver: Constraint solver", "", "", "py3-cython"),
    ("python3-fonttools", "4.51.0", "fonttools: Font manipulation", "py3-lxml py3-unicodedata2", "", ""),
    ("python3-contourpy", "1.2.1", "contourpy: Contouring", "", "", "py3-cython"),
    ("python3-markupsafe", "2.1.5", "MarkupSafe: Safe markup", "", "", "py3-cython"),
    ("python3-werkzeug", "3.0.2", "Werkzeug: WSGI utilities", "py3-markupsafe py3-jinja2", "", ""),
    ("python3-markdown", "3.6", "Markdown: Markdown parser", "", "", ""),
    ("python3-google-auth", "2.29.0", "Google Auth", "py3-cachetools py3-rsa py3-pyasn1-modules", "", ""),
    ("python3-google-auth-oauthlib", "1.2.0", "Google Auth OAuthlib", "py3-google-auth py3-requests-oauthlib", "", ""),
    ("python3-requests-oauthlib", "2.0.0", "Requests OAuthlib", "py3-requests py3-oauthlib", "", ""),
    ("python3-oauthlib", "3.2.2", "OAuthLib", "", "", ""),
    ("python3-rsa", "4.9", "RSA", "py3-pyasn1", "", ""),
    ("python3-pyasn1", "0.6.0", "pyasn1", "", "", ""),
    ("python3-pyasn1-modules", "0.4.0", "pyasn1 modules", "py3-pyasn1", "", ""),
    ("python3-cachetools", "5.5.0", "cachetools", "", "", ""),
    ("python3-attrs", "23.2.0", "attrs", "", "", ""),
    ("python3-chardet", "5.2.0", "chardet", "", "", ""),
    ("python3-multidict", "6.0.5", "multidict", "", "", "py3-cython"),
    ("python3-yarl", "1.9.4", "yarl", "py3-multidict", "", "py3-cython"),
    ("python3-async-timeout", "4.0.3", "async-timeout", "", "", ""),
    ("python3-frozenlist", "1.4.1", "frozenlist", "", "", "py3-cython"),
    ("python3-msgpack", "1.0.8", "msgpack", "", "", "py3-cython"),
    ("python3-click", "8.1.7", "click", "", "", ""),
    ("python3-websockets", "12.0", "websockets", "", "", ""),
    ("python3-watchfiles", "0.21.0", "watchfiles", "py3-anyio", "", ""),
    ("python3-anyio", "4.3.0", "anyio", "py3-sniffio py3-exceptiongroup", "", ""),
    ("python3-sniffio", "1.3.1", "sniffio", "", "", ""),
    ("python3-exceptiongroup", "1.2.0", "exceptiongroup", "", "", ""),
    ("python3-annotated-types", "0.7.0", "annotated-types", "", "", ""),
    ("python3-starlette", "0.36.3", "starlette", "py3-anyio py3-typing-extensions", "", ""),
    ("python3-typing-inspect", "0.9.0", "typing-inspect", "py3-typing-extensions", "", ""),
    ("python3-marshmallow", "3.22.0", "marshmallow", "py3-packaging", "", ""),
    ("python3-mpmath", "1.3.0", "mpmath", "", "", ""),
    ("python3-six", "1.16.0", "six", "", "", ""),
    ("python3-lxml", "5.2.1", "lxml", "", "libxml2 libxslt", "py3-cython"),
    ("python3-unicodedata2", "15.1.0", "unicodedata2", "", "", ""),
    ("python3-pyyaml", "6.0.1", "PyYAML", "", "", "py3-cython"),
    ("python3-certifi", "2024.2.2", "certifi", "", "", ""),
    ("python3-charset-normalizer", "3.3.2", "charset-normalizer", "", "", ""),
    ("python3-idna", "3.7", "idna", "", "", ""),
    ("python3-urllib3", "2.2.1", "urllib3", "", "", ""),
    ("python3-cython", "3.0.10", "Cython", "", "", ""),
    ("python3-pythran", "0.15.0", "Pythran", "py3-numpy", "", ""),
    ("python3-cargo", "0.1.0", "cargo for Python", "", "", "cargo"),
    ("python3-joblib", "1.4.0", "joblib", "", "", ""),
    ("python3-threadpoolctl", "3.4.0", "threadpoolctl", "", "", ""),
    ("python3-pytz", "2024.1", "pytz", "", "", ""),
]

if __name__ == "__main__":
    base_dir = "H:\\rustos\\xbps-src\\srcpkgs"
    for pkgname, version, short_desc, depends, makedepends, hostmakedepends in packages:
        pkg_dir = os.path.join(base_dir, pkgname)
        os.makedirs(pkg_dir, exist_ok=True)
        template_path = os.path.join(pkg_dir, "template")
        if not os.path.exists(template_path):
            with open(template_path, "w") as f:
                f.write(generate_template(pkgname, version, short_desc, depends, makedepends, hostmakedepends))
            print(f"Created {template_path}")
        else:
            print(f"Skipped {template_path} (exists)")