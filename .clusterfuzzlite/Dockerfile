# Pin base-builder-rust by immutable @sha256 digest (verify current digest with:
#   docker buildx imagetools inspect gcr.io/oss-fuzz-base/base-builder-rust:latest)
FROM gcr.io/oss-fuzz-base/base-builder-rust@sha256:0000000000000000000000000000000000000000000000000000000000000000
COPY . $SRC/adaptive-runner-v4
WORKDIR $SRC/adaptive-runner-v4
COPY .clusterfuzzlite/build.sh $SRC/
