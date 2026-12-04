# Pin base-builder-rust by immutable @sha256 digest (verify current digest with:
#   docker buildx imagetools inspect gcr.io/oss-fuzz-base/base-builder-rust:latest)
FROM gcr.io/oss-fuzz-base/base-builder-rust@sha256:04d8f7402b077287a508306c1c16a2eddef2bcf99f12b6bb0cf7b3e00d904b23
COPY . $SRC/adaptive-runner-v4
WORKDIR $SRC/adaptive-runner-v4
COPY .clusterfuzzlite/build.sh $SRC/
