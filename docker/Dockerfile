# ZSE avatar app image (LiveTalking + wav2lip + faster-whisper + Piper). Ollama runs as a separate service.
# Build: docker compose build, run: docker compose up (see README, "Wariant B").
# PyTorch cu128 wheels bundle CUDA/cuDNN, so a plain Ubuntu base is enough; the NVIDIA Container Toolkit
# injects the driver at run time.
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive PIP_NO_CACHE_DIR=1 PIP_DISABLE_PIP_VERSION_CHECK=1 PYTHONUNBUFFERED=1
RUN apt-get update && apt-get install -y --no-install-recommends \
        python3 python3-venv python3-dev build-essential git curl ca-certificates ffmpeg \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /opt/zse
RUN python3 -m venv .venv
ENV PATH=/opt/zse/.venv/bin:$PATH

# heavy, rarely changing layers first
RUN pip install torch==2.9.1 torchaudio==2.9.1 torchvision==0.24.1 --index-url https://download.pytorch.org/whl/cu128
COPY requirements.lock .
RUN pip install -r requirements.lock

COPY patches/ patches/
RUN git clone -q https://github.com/lipku/LiveTalking.git LiveTalking \
    && cd LiveTalking && git checkout -q "$(cat ../patches/LIVETALKING_COMMIT)" \
    && git apply ../patches/livetalking.patch && rm -rf .git

COPY app/ app/
COPY knowledge/ knowledge/
COPY env.sh start.sh assets.sha256 ./
COPY scripts/fetch-assets.sh scripts/avatar-default.sh scripts/
COPY docker/entrypoint.sh /entrypoint.sh
# our code is linked into the upstream tree; avatars + wav2lip weights live in the /data volume
RUN ln -s ../app/zse LiveTalking/zse \
    && ln -s ../../app/tts/piper.py LiveTalking/tts/piper.py \
    && ln -s ../../app/web/zse LiveTalking/web/zse \
    && rm -rf LiveTalking/data/avatars LiveTalking/models \
    && mkdir -p /data/data/avatars /data/models \
    && ln -s /data/data/avatars LiveTalking/data/avatars \
    && ln -s /data/models LiveTalking/models

ENV ZSE_HOME=/opt/zse ZSE_DOCKER=1 HF_HUB_OFFLINE=0 LT_DATA=/data HF_HOME=/models/hf PIPER_VOICE_DIR=/models/piper \
    DL_DIR=/models/downloads OLLAMA_URL=http://127.0.0.1:11434
EXPOSE 8010
# Long start period: the first start downloads models. Docker only marks the container unhealthy, it never restarts it.
HEALTHCHECK --interval=30s --timeout=5s --start-period=600s --retries=3 \
    CMD curl -sf http://127.0.0.1:${PORT:-8010}/zse/health >/dev/null || exit 1
ENTRYPOINT ["bash", "/entrypoint.sh"]
