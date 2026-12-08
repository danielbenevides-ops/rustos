#!/usr/bin/env python3
"""
yamiwall-wayland: Port of yamiwall's "espectro" scene to Wayland
================================================================

This is a Python implementation of the yamiwall "espectro" (point cloud/spectrogram)
scene, adapted for Wayland using wlroots protocols and PipeWire for audio capture.

Original C implementation: /tmp/yamiwall_extracted2/yamiwall/src/points.c
Color palette derived from yamiwall:
  Accent (sakura):     #d9577c
  Background:          #07060c
  Surface:             #0d0b18
  Overlay:             #161229
  Text:                #ece6ff
  Subtle:              #56304f
"""

import os
import sys
import math
import time
import random
import threading
import subprocess
import struct
import array
from dataclasses import dataclass, field
from typing import List, Optional, Tuple
from collections import deque

# Try to import Wayland/EGL dependencies
try:
    import pywayland.client as wl
    import pywayland.protocol.wayland as wl_proto
    import pywayland.protocol.wlr_layer_shell_unstable_v1 as layer_shell
    import pywayland.protocol.ext_session_lock_v1 as session_lock
    HAS_WAYLAND = True
except ImportError:
    HAS_WAYLAND = False
    print("Warning: pywayland not available. Running in headless/test mode.")

try:
    import gi
    gi.require_version('Gst', '1.0')
    gi.require_version('GstAudio', '1.0')
    from gi.repository import Gst, GstAudio, GLib
    HAS_GSTREAMER = True
except ImportError:
    HAS_GSTREAMER = False
    print("Warning: GStreamer not available. Using synthetic audio.")

try:
    import numpy as np
    HAS_NUMPY = True
except ImportError:
    HAS_NUMPY = False
    print("Warning: numpy not available. Using pure Python math.")

try:
    from PIL import Image, ImageDraw
    HAS_PIL = True
except ImportError:
    HAS_PIL = False

# ─── Constants ────────────────────────────────────────────────────────────────
# yamiwall color palette
ACCENT = 0xd9577c        # sakura
BG = 0x07060c            # deep graphite
SURFACE = 0x0d0b18       # dark graphite
OVERLAY = 0x161229       # overlay
TEXT = 0xece6ff          # text
SUBTLE = 0x56304f        # subtle

# Sky gradient (from yamiwall.c)
SKY_COLORS = [
    0x07060c,  # sky-0
    0x0d0b18,  # sky-1
    0x161229,  # sky-2
    0x241a3b,  # sky-3
    0x382347,  # sky-4
    0x56304f,  # sky-5 (subtle)
    0x7a3e57,  # sky-6
]

# Spectrogram parameters (matching points.c)
PNX_MAX = 4096
PNZ_MAX = 400
AN = 1024  # FFT size

# ─── Utility Functions ────────────────────────────────────────────────────────
def rgb(r: int, g: int, b: int) -> int:
    return (r << 16) | (g << 8) | b

def mix(a: int, b: int, t: float) -> int:
    if t <= 0: return a
    if t >= 1: return b
    t256 = int(t * 256)
    return (
        (((a >> 16) & 255) * (256 - t256) + ((b >> 16) & 255) * t256) >> 8 << 16
    ) | (
        (((a >> 8) & 255) * (256 - t256) + ((b >> 8) & 255) * t256) >> 8 << 8
    ) | (
        ((a & 255) * (256 - t256) + (b & 255) * t256) >> 8
    )

def hash1(i: int, s: int) -> float:
    h = (i * 374761393 + s * 668265263) & 0xffffffff
    h = (h ^ (h >> 13)) * 1274126177 & 0xffffffff
    return ((h ^ (h >> 16)) & 0xffffff) / 16777216.0

def vnoise(x: float, s: int) -> float:
    i = int(math.floor(x))
    f = x - i
    u = f * f * (3 - 2 * f)
    return hash1(i, s) + (hash1(i + 1, s) - hash1(i, s)) * u

def fbm(x: float, s: int) -> float:
    return (vnoise(x, s) * 0.6 +
            vnoise(x * 2.1, s + 7) * 0.28 +
            vnoise(x * 4.3, s + 13) * 0.12)

# ─── Noise Texture (tileable 2D noise) ────────────────────────────────────────
class NoiseTexture:
    """Tileable 2D noise texture (matches nt_build/nt from points.c)"""
    def __init__(self, size: int = 256):
        self.size = size
        self.data = [0.0] * (size * size)
        self.build()

    def build(self):
        for y in range(self.size):
            for x in range(self.size):
                v = 0.0
                amp = 0.5
                tot = 0.0
                for p in [64, 32, 16, 8, 4]:
                    n = self.size // p
                    fx = x / p
                    fy = y / p
                    ix = int(fx)
                    iy = int(fy)
                    tx = fx - ix
                    ty = fy - iy
                    tx = tx * tx * (3 - 2 * tx)
                    ty = ty * ty * (3 - 2 * ty)

                    a = hash1((ix % n) * 7919 + (iy % n) * 104729, p)
                    b = hash1(((ix + 1) % n) * 7919 + (iy % n) * 104729, p)
                    c = hash1((ix % n) * 7919 + ((iy + 1) % n) * 104729, p)
                    d = hash1(((ix + 1) % n) * 7919 + ((iy + 1) % n) * 104729, p)

                    v += amp * ((a + (b - a) * tx) * (1 - ty) + (c + (d - c) * tx) * ty)
                    tot += amp
                    amp *= 0.55
                self.data[y * self.size + x] = v / tot

    def sample(self, x: float, y: float) -> float:
        x *= self.size
        y *= self.size
        ix = int(math.floor(x))
        iy = int(math.floor(y))
        tx = x - ix
        ty = y - iy
        x0 = ix & (self.size - 1)
        y0 = iy & (self.size - 1)
        x1 = (ix + 1) & (self.size - 1)
        y1 = (iy + 1) & (self.size - 1)

        a = self.data[y0 * self.size + x0]
        b = self.data[y0 * self.size + x1]
        c = self.data[y1 * self.size + x0]
        d = self.data[y1 * self.size + x1]

        return (a + (b - a) * tx) * (1 - ty) + (c + (d - c) * tx) * ty

# ─── FFT Implementation ───────────────────────────────────────────────────────
def fft(re: list, im: list):
    """Radix-2 in-place FFT (matching points.c)"""
    n = len(re)
    # Bit reversal
    for i in range(1, n):
        j = 0
        bit = n >> 1
        while j & bit:
            j ^= bit
            bit >>= 1
        j ^= bit
        if i < j:
            re[i], re[j] = re[j], re[i]
            im[i], im[j] = im[j], im[i]

    # Cooley-Tukey
    length = 2
    while length <= n:
        ang = -2 * math.pi / length
        wr = math.cos(ang)
        wi = math.sin(ang)
        for i in range(0, n, length):
            cr = 1.0
            ci = 0.0
            for k in range(length // 2):
                a = i + k
                b = a + length // 2
                tr = re[b] * cr - im[b] * ci
                ti = re[b] * ci + im[b] * cr
                re[b] = re[a] - tr
                im[b] = im[a] - ti
                re[a] += tr
                im[a] += ti
                ncr = cr * wr - ci * wi
                ci = cr * wi + ci * wr
                cr = ncr
        length <<= 1

# ─── Audio Capture (PipeWire/PulseAudio via GStreamer) ────────────────────────
class AudioCapture:
    """Captures system audio via PipeWire loopback using GStreamer"""
    def __init__(self, sample_rate: int = 48000, channels: int = 2, buffer_size: int = AN * 2):
        self.sample_rate = sample_rate
        self.channels = channels
        self.buffer_size = buffer_size
        self.ring_buffer = array.array('f', [0.0] * buffer_size)
        self.write_pos = 0
        self.level = 0.0
        self.ok = False
        self.pipeline = None
        self.appsink = None

        if HAS_GSTREAMER:
            self._init_gstreamer()

    def _init_gstreamer(self):
        Gst.init(None)

        # Pipeline: pipewiresrc (loopback) -> audioconvert -> audioresample -> appsink
        pipeline_str = (
            "pipewiresrc "
            "properties='{\"media.class\": \"Audio/Sink\", \"node.name\": \"yamiwall-loopback\"}' "
            "! audioconvert ! audioresample "
            "! audio/x-raw,format=F32LE,rate={rate},channels={ch},layout=interleaved "
            "! appsink name=sink emit-signals=true max-buffers=1 drop=true sync=false"
        ).format(rate=self.sample_rate, ch=self.channels)

        try:
            self.pipeline = Gst.parse_launch(pipeline_str)
            self.appsink = self.pipeline.get_by_name("sink")
            self.appsink.connect("new-sample", self._on_new_sample)
            self.pipeline.set_state(Gst.State.PLAYING)
            self.ok = True
            print("Audio capture: PipeWire loopback active")
        except Exception as e:
            print(f"Audio capture failed: {e}")
            self.ok = False

    def _on_new_sample(self, sink):
        sample = sink.emit("pull-sample")
        if not sample:
            return Gst.FlowReturn.OK

        buf = sample.get_buffer()
        if not buf:
            return Gst.FlowReturn.OK

        success, map_info = buf.map(Gst.MapFlags.READ)
        if not success:
            return Gst.FlowReturn.OK

        # Convert to float array
        data = struct.unpack(f'{len(map_info.data)//4}f', map_info.data)
        buf.unmap(map_info)

        # Mix channels to mono and write to ring buffer
        for i in range(0, len(data), self.channels):
            s = sum(data[i:i+self.channels]) / self.channels
            self.ring_buffer[self.write_pos] = s
            self.write_pos = (self.write_pos + 1) & (self.buffer_size - 1)

        # Update level (RMS)
        rms = math.sqrt(sum(s*s for s in data[::self.channels]) / (len(data)//self.channels))
        self.level = self.level * 0.9 + rms * 0.1

        return Gst.FlowReturn.OK

    def get_spectrum(self, num_bands: int) -> List[float]:
        """Compute log-frequency spectrum (matching audio_spectrum from points.c)"""
        if not self.ok:
            return [0.0] * num_bands

        # Get last AN samples
        re = [0.0] * AN
        im = [0.0] * AN

        # Hann window
        for i in range(AN):
            idx = (self.write_pos - AN + i) & (self.buffer_size - 1)
            s = self.ring_buffer[idx]
            win = 0.5 - 0.5 * math.cos(2 * math.pi * i / (AN - 1))
            re[i] = s * win
            im[i] = 0.0

        fft(re, im)

        # Log-frequency bands: 30 Hz .. 16 kHz
        binhz = self.sample_rate / AN
        spectrum = []

        for i in range(num_bands):
            f0 = 30.0 * (16000.0 / 30.0) ** (i / num_bands)
            f1 = 30.0 * (16000.0 / 30.0) ** ((i + 1) / num_bands)
            b0 = max(1, int(f0 / binhz))
            b1 = min(AN // 2 - 1, int(f1 / binhz))
            if b1 < b0:
                b1 = b0

            m = 0.0
            for b in range(b0, b1 + 1):
                v = re[b] * re[b] + im[b] * im[b]
                if v > m:
                    m = v

            # dB -> 0..1 with high-frequency boost
            db = 10.0 * math.log10(m + 1e-9) + 6.0 * (i / num_bands) * 4.0
            v = (db + 50.0) / 55.0
            spectrum.append(max(0.0, min(1.2, v)))

        return spectrum

    def cleanup(self):
        if self.pipeline:
            self.pipeline.set_state(Gst.State.NULL)

# ─── Synthetic Audio (fallback) ───────────────────────────────────────────────
class SyntheticAudio:
    """Generates synthetic spectrogram when no audio input"""
    def __init__(self, num_bands: int):
        self.num_bands = num_bands
        self.time = 0.0
        self.prev_spectrum = [0.0] * num_bands
        self.smooth = [0.0] * num_bands
        self.slow = [0.0] * num_bands

    def get_spectrum(self, dt: float) -> List[float]:
        self.time += dt
        spectrum = [0.0] * self.num_bands

        for i in range(self.num_bands):
            u = i / self.num_bands

            # Base hills (wide terrain)
            hill = (NoiseTexture().sample(u * 0.45, self.time * 0.006 * 0.35) * 0.62 +
                    NoiseTexture().sample(u * 1.2 + 0.3, self.time * 0.006 * 0.8) * 0.32 +
                    NoiseTexture().sample(u * 3.0 + 0.6, self.time * 0.006 * 1.8) * 0.08)
            hill = hill * hill * 2.7 + (NoiseTexture().sample(u * 9.0 + 0.2, self.time * 0.006 * 4.0) - 0.5) * 0.035

            # Ridges (vertical streaks)
            rg = NoiseTexture().sample(u * 16.0 + 0.37, self.time * 0.006 * 0.25)
            rg = 1.0 - abs(rg * 2.0 - 1.0)
            hill += rg * rg * 0.08

            # Breathing bands
            band = NoiseTexture().sample(u * 2.2 + 0.7, self.time * 0.04)

            # Sharp sparse peaks (skyline)
            sp = NoiseTexture().sample(u * 34.0 + 0.1, self.time * 0.45) * (
                0.35 + 0.9 * NoiseTexture().sample(u * 3.0 + 0.9, self.time * 0.12)
            )
            sp = sp * sp * sp * sp * 2.2

            syn = hill + band * band * 0.35
            v = syn

            # Temporal smoothing (attack fast, decay slow)
            p = self.prev_spectrum[i]
            v = v > p and p + (v - p) * 0.65 or p + (v - p) * 0.18
            self.prev_spectrum[i] = v
            spectrum[i] = v

        return spectrum

# ─── Spectrogram Point Cloud (core rendering) ─────────────────────────────────
@dataclass
class SpectrogramState:
    """State for the espectro point cloud renderer"""
    width: int
    height: int
    scale: int = 3

    # Derived
    pnx: int = 0
    pnz: int = 0

    # Geometry (precomputed)
    pc_by: List[float] = field(default_factory=list)
    pc_ky: List[float] = field(default_factory=list)
    pc_fade: List[float] = field(default_factory=list)
    pc_age: List[float] = field(default_factory=list)
    pc_gap: List[float] = field(default_factory=list)
    pc_dx: float = 0.0

    # History buffers
    pc_hist: List[float] = field(default_factory=list)
    pc_spk: List[float] = field(default_factory=list)
    pc_head: int = 0
    pc_rows: int = 0
    pc_row_t: float = 0.0
    pc_prev: List[float] = field(default_factory=list)

    # Screen accumulation
    pc_acc: List[int] = field(default_factory=list)

    # Noise
    noise: NoiseTexture = field(default_factory=NoiseTexture)
    pc_rand: List[int] = field(default_factory=list)

    # Tone mapping
    pc_tone: List[int] = field(default_factory=list)

    # Audio
    audio: Optional[AudioCapture] = None
    synthetic: Optional[SyntheticAudio] = None
    use_real_audio: bool = True

    def __post_init__(self):
        self.alloc(self.width, self.height)

    def alloc(self, w: int, h: int):
        self.width = w
        self.height = h

        # Scale affects internal resolution
        sc = self.scale
        self.width = (w + sc - 1) // sc
        self.height = (h + sc - 1) // sc

        # Grid size (matching points.c)
        self.pnx = self.width * 6 // 10
        if self.pnx > PNX_MAX:
            self.pnx = PNX_MAX
        self.pnz = self.height * 11 // 20
        if self.pnz > PNZ_MAX:
            self.pnz = PNZ_MAX

        # Precompute geometry
        self.pc_by = [0.0] * self.pnz
        self.pc_ky = [0.0] * self.pnz
        self.pc_fade = [0.0] * self.pnz
        self.pc_age = [0.0] * self.pnz
        self.pc_gap = [0.0] * self.pnz

        for j in range(self.pnz):
            k = j / (self.pnz - 1) if self.pnz > 1 else 0
            kk = k * (0.75 + 0.25 * k)
            self.pc_by[j] = self.height * (0.36 + 0.72 * kk)
            self.pc_ky[j] = self.height * (0.17 + 0.22 * k)
            self.pc_age[j] = math.exp(-j / 45.0)

            if k < 0.04:
                self.pc_fade[j] = 0.55 + 11.0 * k
            else:
                self.pc_fade[j] = 1.0 - 0.55 * (k ** 3.0)

            self.pc_gap[j] = (self.pc_by[j + 1] - self.pc_by[j]) if j + 1 < self.pnz else self.pc_gap[j - 1]

        self.pc_dx = self.width * 1.02 / self.pnx

        # Buffers
        self.pc_hist = [0.0] * (self.pnx * self.pnz)
        self.pc_spk = [0.0] * (self.pnx * self.pnz)
        self.pc_acc = [0] * (self.width * self.height)
        self.pc_prev = [0.0] * self.pnx

        # Random for dithering
        self.pc_rand = [random.randint(0, 255) for _ in range(65536)]

        # Tone mapping
        self.pc_tone = [0] * 1024
        for i in range(1024):
            g = 1.0 - math.exp(-i / 1024.0 * 5.5)
            g = g ** 1.15
            c = int(g * 210)
            self.pc_tone[i] = rgb(c, c, int(c * 0.97))

        # Audio
        if self.use_real_audio and HAS_GSTREAMER:
            self.audio = AudioCapture()
            if not self.audio.ok:
                self.audio = None
        if not self.audio:
            self.synthetic = SyntheticAudio(self.pnx)

    def push_row(self, spectrum: List[float], dt: float):
        """Push a new row into the history buffer"""
        self.pc_head = (self.pc_head + 1) % self.pnz
        self.pc_rows += 1
        rt = self.pc_rows * 0.006

        row = self.pc_hist[self.pc_head * self.pnx:(self.pc_head + 1) * self.pnx]
        spk = self.pc_spk[self.pc_head * self.pnx:(self.pc_head + 1) * self.pnx]

        # Smooth spectrum for hills
        smooth = [0.0] * self.pnx
        tmp = list(spectrum)
        rad = self.pnx // 80 + 1
        for _ in range(2):
            acc = 0.0
            n = 0
            for i in range(-rad, self.pnx + rad):
                if i + rad < self.pnx:
                    acc += tmp[i + rad]
                    n += 1
                if i - rad - 1 >= 0:
                    acc -= tmp[i - rad - 1]
                    n -= 1
                if 0 <= i < self.pnx:
                    smooth[i] = acc / max(1, n)
            tmp = list(smooth)

        # Slow temporal smoothing
        for i in range(self.pnx):
            self.slow[i] = self.slow[i] * 0.88 + smooth[i] * 0.12

        # Generate row
        w = self.audio.level * 40.0 if self.audio and self.audio.ok else 0.0
        if w > 1: w = 1.0

        for i in range(self.pnx):
            u = i / self.pnx

            # Hills
            hill = (self.noise.sample(u * 0.45, rt * 0.35) * 0.62 +
                    self.noise.sample(u * 1.2 + 0.3, rt * 0.8) * 0.32 +
                    self.noise.sample(u * 3.0 + 0.6, rt * 1.8) * 0.08)
            hill = hill * hill * 2.7 + (self.noise.sample(u * 9.0 + 0.2, rt * 4.0) - 0.5) * 0.035

            # Ridges
            rg = self.noise.sample(u * 16.0 + 0.37, rt * 0.25)
            rg = 1.0 - abs(rg * 2.0 - 1.0)
            hill += rg * rg * 0.08

            # Synthetic
            band = self.noise.sample(u * 2.2 + 0.7, self.pc_rows * 0.04)
            sp = self.noise.sample(u * 34.0 + 0.1, self.pc_rows * 0.45) * (
                0.35 + 0.9 * self.noise.sample(u * 3.0 + 0.9, self.pc_rows * 0.12)
            )
            sp = sp * sp * sp * sp * 2.2
            syn = hill + band * band * 0.35

            v = syn * (1 - w * 0.5) + self.slow[i] * 0.75 * w if w > 0 else syn

            # Detail (peaks)
            det = spectrum[i] - smooth[i]
            s = sp * (1 - w) + (det * det * 3.0 if det > 0 else 0) * w if w > 0 else sp
            spk[i] = s

            # Temporal smoothing
            p = self.pc_prev[i]
            v = p + (v - p) * (0.65 if v > p else 0.18)
            self.pc_prev[i] = v
            row[i] = v

        # Peak clustering (3 columns)
        for i in range(1, self.pnx - 1):
            spk[i] = spk[i] * 0.5 + (spk[i - 1] + spk[i + 1]) * 0.35

        # Neighbor mixing
        for i in range(1, self.pnx - 1):
            a, b, c = row[i - 1], row[i], row[i + 1]
            m = (a + b + c) / 3
            row[i] = b if b > m else m * 0.6 + b * 0.4

    def render_frame(self, dt: float) -> List[int]:
        """Render one frame, returns pixel buffer (0xRRGGBB)"""
        # Push audio rows
        self.pc_row_t += dt
        while self.pc_row_t >= 1.0 / 30:
            self.pc_row_t -= 1.0 / 30
            if self.audio and self.audio.ok:
                spectrum = self.audio.get_spectrum(self.pnx)
            else:
                spectrum = self.synthetic.get_spectrum(dt)
            self.push_row(spectrum, dt)

        # Clear accumulator
        for i in range(len(self.pc_acc)):
            self.pc_acc[i] = 0

        HAMP = 0.85
        frame_id = int(time.time() * 30)

        # Voxel Space rendering (front to back)
        ytop = [self.height] * self.width

        for j in range(self.pnz - 1, -1, -1):
            r = (self.pc_head - j + self.pnz) % self.pnz
            jn = min(j + 8, self.pnz - 1)
            rn = (self.pc_head - jn + self.pnz) % self.pnz

            row = self.pc_hist[r * self.pnx:(r + 1) * self.pnx]
            nrow = self.pc_hist[rn * self.pnx:(rn + 1) * self.pnx]
            srow = self.pc_spk[r * self.pnx:(r + 1) * self.pnx]

            by = self.pc_by[j]
            ky = self.pc_ky[j] * HAMP
            row_id = (self.pc_rows - j) * 2654435761 & 0xffffffff
            fade = self.pc_fade[j]
            age = self.pc_age[j]

            for x in range(self.width):
                i = x * self.pnx // self.width
                base = row[i]
                h = base + srow[i] * age
                y = int(by - ky * h)
                if y < 0: y = 0

                y1 = ytop[x]
                if y >= y1:
                    continue
                ytop[x] = y

                # Lighting from slope
                slope = (base - nrow[i]) * 7.0
                if slope < -0.45:
                    lit = 0.05
                elif slope > 0.55:
                    lit = 1.0
                else:
                    lit = 0.05 + 0.95 * (slope + 0.45)
                lit = math.sqrt(lit) * lit

                b = (0.30 + 0.70 * (1.0 if h > 1 else h)) * lit * fade
                level = int(b * 430)

                seed = row_id ^ (i * 40503)
                for yy in range(y, min(y1, self.height)):
                    rr = self.pc_rand[(seed + yy * 7919) & 65535]
                    if rr < 72:
                        continue
                    flick = self.pc_rand[(rr + frame_id * 13 + x) & 65535]
                    v = level * (rr + 150) // 405 * (220 + (flick >> 3)) // 256
                    if v > 1023: v = 1023
                    self.pc_acc[yy * self.width + x] = v

        # Map to colors
        fb = [0] * (self.width * self.height)
        for k in range(len(self.pc_acc)):
            v = self.pc_acc[k]
            fb[k] = self.pc_tone[v] if v else 0

        return fb

# ─── Wayland Layer Surface (wallpaper layer) ──────────────────────────────────
class YamiwallLayer:
    """Wayland layer surface for wallpaper"""
    def __init__(self, state: SpectrogramState):
        self.state = state
        self.running = False
        self.display = None
        self.registry = None
        self.compositor = None
        self.layer_shell = None
        self.shm = None
        self.surface = None
        self.layer_surface = None
        self.output = None
        self.buffers = []
        self.current_buffer = 0
        self.width = 0
        self.height = 0

    def connect(self):
        if not HAS_WAYLAND:
            print("Running in headless mode (no Wayland)")
            return False

        self.display = wl.Display()
        self.display.connect()
        self.registry = self.display.get_registry()

        def registry_global(registry, name, interface, version):
            if interface == "wl_compositor":
                self.compositor = registry.bind(name, wl_proto.Compositor, 4)
            elif interface == "wl_shm":
                self.shm = registry.bind(name, wl_proto.Shm, 1)
            elif interface == "zwlr_layer_shell_v1":
                self.layer_shell = registry.bind(name, layer_shell.LayerShellV1, 1)
            elif interface == "wl_output":
                if not self.output:
                    self.output = registry.bind(name, wl_proto.Output, 3)

        def registry_global_remove(registry, name):
            pass

        self.registry.dispatcher["global"] = registry_global
        self.registry.dispatcher["global_remove"] = registry_global_remove

        self.display.roundtrip()
        return all([self.compositor, self.shm, self.layer_shell, self.output])

    def create_surface(self, width: int, height: int):
        self.width = width
        self.height = height
        self.surface = self.compositor.create_surface()
        self.layer_surface = self.layer_shell.get_layer_surface(
            self.surface, self.output,
            layer_shell.LayerShellV1Layer.BACKGROUND,
            "yamiwall",
            None
        )
        self.layer_surface.set_size(0, 0)
        self.layer_surface.set_anchor(
            layer_shell.LayerSurfaceV1Anchor.TOP |
            layer_shell.LayerSurfaceV1Anchor.BOTTOM |
            layer_shell.LayerSurfaceV1Anchor.LEFT |
            layer_shell.LayerSurfaceV1Anchor.RIGHT
        )
        self.layer_surface.set_exclusive_zone(-1)
        self.surface.commit()

        # Create buffers
        self._create_buffers()

    def _create_buffers(self):
        stride = self.width * 4
        size = stride * self.height

        for _ in range(2):
            # Create shm pool
            fd = os.memfd_create("yamiwall-buffer")
            os.ftruncate(fd, size)
            data = mmap.mmap(fd, size, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)
            pool = self.shm.create_pool(fd, size)
            buffer = pool.create_buffer(0, self.width, self.height, stride, wl_proto.ShmFormat.ARGB8888)
            self.buffers.append((buffer, data, fd))
            pool.destroy()

    def render_loop(self):
        self.running = True
        last_time = time.time()

        while self.running:
            now = time.time()
            dt = now - last_time
            last_time = now

            if dt > 0.1:
                dt = 0.1

            # Render frame
            fb = self.state.render_frame(dt)

            # Write to buffer
            buffer, data, _ = self.buffers[self.current_buffer]
            self._write_buffer(data, fb)

            # Attach and commit
            self.surface.attach(buffer, 0, 0)
            self.surface.damage_buffer(0, 0, self.width, self.height)
            self.surface.commit()

            self.current_buffer = 1 - self.current_buffer

            # Target ~30 FPS
            elapsed = time.time() - now
            sleep_time = max(0, 1/30 - elapsed)
            if sleep_time > 0:
                time.sleep(sleep_time)

            # Process Wayland events
            self.display.dispatch_pending()

    def _write_buffer(self, data: mmap.mmap, fb: List[int]):
        """Write framebuffer to shared memory"""
        # Convert 0xRRGGBB to ARGB8888 (little endian)
        for i, pixel in enumerate(fb):
            r = (pixel >> 16) & 255
            g = (pixel >> 8) & 255
            b = pixel & 255
            offset = i * 4
            data[offset] = b
            data[offset + 1] = g
            data[offset + 2] = r
            data[offset + 3] = 255  # alpha

    def cleanup(self):
        self.running = False
        for buffer, data, fd in self.buffers:
            data.close()
            os.close(fd)
            buffer.destroy()
        if self.layer_surface:
            self.layer_surface.destroy()
        if self.surface:
            self.surface.destroy()
        if self.display:
            self.display.disconnect()

# ─── Main Entry Point ─────────────────────────────────────────────────────────
def main():
    import argparse

    parser = argparse.ArgumentParser(description="yamiwall-wayland: espectro scene for Wayland")
    parser.add_argument("--scale", type=int, default=3, help="Render scale (default: 3)")
    parser.add_argument("--fps", type=int, default=30, help="Target FPS (default: 30)")
    parser.add_argument("--width", type=int, default=1920, help="Output width")
    parser.add_argument("--height", type=int, default=1080, help="Output height")
    parser.add_argument("--no-audio", action="store_true", help="Disable audio capture")
    parser.add_argument("--headless", action="store_true", help="Run without Wayland (generate frames)")
    parser.add_argument("--output-dir", type=str, help="Output directory for headless mode")
    parser.add_argument("--frames", type=int, default=300, help="Number of frames in headless mode")
    args = parser.parse_args()

    # Initialize state
    state = SpectrogramState(
        width=args.width,
        height=args.height,
        scale=args.scale
    )
    state.use_real_audio = not args.no_audio

    if args.headless:
        # Headless frame generation
        if not args.output_dir:
            print("Error: --output-dir required for headless mode")
            return 1

        os.makedirs(args.output_dir, exist_ok=True)
        print(f"Generating {args.frames} frames to {args.output_dir}...")

        if not HAS_PIL:
            print("Error: PIL/Pillow required for headless mode")
            return 1

        last_time = time.time()
        for frame in range(args.frames):
            now = time.time()
            dt = now - last_time
            last_time = now

            fb = state.render_frame(dt)

            # Save as PNG
            img = Image.new('RGB', (state.width, state.height))
            pixels = []
            for pixel in fb:
                pixels.append(((pixel >> 16) & 255, (pixel >> 8) & 255, pixel & 255))
            img.putdata(pixels)
            img.save(os.path.join(args.output_dir, f"frame_{frame:04d}.png"))

            if frame % 30 == 0:
                print(f"  Frame {frame}/{args.frames}")

        print("Done!")
        return 0

    # Wayland mode
    layer = YamiwallLayer(state)
    if not layer.connect():
        print("Failed to connect to Wayland")
        return 1

    # Get output geometry
    # Note: In real implementation, wait for output geometry events
    layer.create_surface(args.width, args.height)

    try:
        layer.render_loop()
    except KeyboardInterrupt:
        pass
    finally:
        layer.cleanup()
        if state.audio:
            state.audio.cleanup()

    return 0

if __name__ == "__main__":
    sys.exit(main())