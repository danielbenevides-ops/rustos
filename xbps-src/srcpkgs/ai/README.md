# RUSTOS AI/ML Packages

This directory contains xbps package templates for AI/ML frameworks and tools with support for CPU, CUDA, ROCm, and other accelerator variants.

## Package Categories

### PyTorch
| Package | Variant | Description |
|---------|---------|-------------|
| `pytorch-cpu` | CPU | PyTorch CPU-only build with MKL-DNN, NNPACK, QNNPACK |
| `pytorch-cuda` | CUDA | PyTorch with CUDA 12.x, cuDNN, NCCL support |
| `pytorch-rocm` | ROCm | PyTorch with ROCm/HIP for AMD GPUs |

### TensorFlow
| Package | Variant | Description |
|---------|---------|-------------|
| `tensorflow-cpu` | CPU | TensorFlow 2.x CPU-only build with XLA |
| `tensorflow-cuda` | CUDA | TensorFlow with CUDA, cuDNN, TensorRT |

### ONNX Runtime
| Package | Variant | Description |
|---------|---------|-------------|
| `onnxruntime-cpu` | CPU | ONNX Runtime with DNNL/oneDNN |
| `onnxruntime-cuda` | CUDA | ONNX Runtime with CUDA, cuDNN, TensorRT |
| `onnxruntime-tensorrt` | TensorRT | ONNX Runtime optimized for TensorRT |

### llama.cpp / GGML
| Package | Variant | Description |
|---------|---------|-------------|
| `llama.cpp-cpu` | CPU | llama.cpp with BLAS (OpenBLAS) |
| `llama.cpp-cuda` | CUDA | llama.cpp with cuBLAS |
| `llama.cpp-vulkan` | Vulkan | llama.cpp with Vulkan compute |
| `llama.cpp-metal` | Metal | llama.cpp with Metal (macOS/ARM64) |
| `ggml` | CPU | Standalone GGML tensor library |
| `ggml-cuda` | CUDA | GGML with CUDA support |
| `ggml-vulkan` | Vulkan | GGML with Vulkan support |

### Model Servers & Inference
| Package | Variant | Description |
|---------|---------|-------------|
| `ollama` | Universal | Ollama model server (CUDA + ROCm) |
| `vllm-cpu` | CPU | vLLM high-throughput inference |
| `vllm-cuda` | CUDA | vLLM with CUDA kernels |
| `vllm-rocm` | ROCm | vLLM with ROCm/HIP |

### Hugging Face Ecosystem
| Package | Description |
|---------|-------------|
| `huggingface-hub` | HF Hub CLI and Python library |
| `python-datasets` | HF Datasets library |
| `python-tokenizers` | HF Tokenizers (Rust-backed) |

### Training Frameworks
| Package | Description |
|---------|-------------|
| `accelerate` | HF Accelerate for distributed training |
| `deepspeed` | DeepSpeed optimization library (CUDA) |

### Model Quantization
| Package | Description |
|---------|-------------|
| `auto-gptq` | GPTQ quantization (CUDA) |
| `auto-awq` | AWQ quantization (CUDA) |
| `ggml` | GGML/GGUF quantization (CPU/CUDA/Vulkan) |

### Metapackages
| Package | Description |
|---------|-------------|
| `ai-base` | Base AI/ML dependencies (CPU) |
| `ai-cuda` | Full CUDA AI stack |
| `ai-rocm` | Full ROCm AI stack |

## Building Packages

```bash
# Build CPU-only stack
xbps-src pkg ai-base

# Build CUDA stack (requires NVIDIA GPU + CUDA toolkit)
xbps-src pkg ai-cuda

# Build ROCm stack (requires AMD GPU + ROCm)
xbps-src pkg ai-rocm

# Build individual packages
xbps-src pkg pytorch-cuda
xbps-src pkg tensorflow-cuda
xbps-src pkg vllm-cuda
xbps-src pkg ollama
```

## Dependencies

### CUDA Stack Requires
- `cuda-toolkit` (12.x)
- `cudnn` (8.x/9.x)
- `nccl` (2.x)
- `tensorrt` (8.x/9.x)

### ROCm Stack Requires
- `rocm-hip-sdk` (6.x)
- `rocm-opencl`
- `rocm-miopen`
- `rocm-rccl`

### Common Dependencies
- `python3` (3.12+)
- `openblas` / `blas`
- `eigen3`
- `onednn` (oneDNN/DNNL)
- `protobuf`, `flatbuffers`

## Installation

```bash
# Install CPU base
xbps-install ai-base

# Install CUDA stack
xbps-install ai-cuda

# Install ROCm stack
xbps-install ai-rocm

# Install specific framework
xbps-install pytorch-cuda tensorflow-cuda vllm-cuda ollama
```

## Notes

- All packages use `build_style` appropriate for the project (cmake, python, cargo, go, bazel, meta)
- CUDA/ROCm variants conflict with each other and CPU variants
- Metapackages (`ai-*`) are `build_style=meta` - no compilation needed
- Python packages are built as wheels and installed via pip
- Versions should be updated when upstream releases new versions
- Checksums are placeholders - update with actual sha256 sums