# Kinetren — build in Docker, run on the host (change github-ci-docker-build).
#
# The build itself lives in src/scripts/release-build.sh and the container
# recipe in src/packaging/Dockerfile; these targets only call them, so
# `make`, `finish.sh --release` and the release workflow cannot drift apart.
# Building needs Docker, make and git; running needs the system FFmpeg 6/7/8/9.

RUST     := src
DIST     := $(RUST)/target/dist-out
# the unpacked tarball directory of the last build (there is only one:
# release-build.sh clears dist-out before packing)
STAGEDIR  = $(firstword $(patsubst %/kinetren,%,$(wildcard $(DIST)/kinetren-*-linux-*/kinetren)))

.PHONY: all build install run test clean help docker-check windows windows-test ffmpeg-test hw-test test-stretch flatpak-sources flatpak

all: build ## the default: same as `make build`

help: ## list the targets
	@echo "Kinetren — make targets:"
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | sed -E 's/^([a-z-]+):.*## /  make \1\t/' | expand -t 20

build: docker-check ## build the release tarball in Docker (src/target/dist-out)
	$(RUST)/scripts/release-build.sh

windows: docker-check ## cross-build the Windows zip in Docker (src/target/dist-out)
	$(RUST)/scripts/release-build.sh --target windows

windows-test: docker-check ## developers: the workspace tests for Windows under wine, in Docker
	$(RUST)/scripts/windows-test.sh

ffmpeg-test: docker-check ## developers: the FFmpeg tests against FFmpeg 9 built from source, in Docker
	$(RUST)/scripts/ffmpeg-test.sh

flatpak: ## build, lint and check the Flatpak locally (needs flatpak and flatpak-builder)
	$(RUST)/scripts/flatpak-build.sh

flatpak-sources: ## developers: regenerate the Flatpak's offline crate sources from src/Cargo.lock
	python3 $(RUST)/scripts/flatpak-cargo-sources.py

# on the host, not in Docker: the proof needs this machine's render node and VAAPI driver, and
# with KT_EXPECT_HW set t963 FAILS unless VAAPI opens (hw-encode-context D8)
hw-test: ## developers: prove hardware encoding on this machine (VAAPI render node, t963)
	cd $(RUST) && KT_EXPECT_HW=$${KT_EXPECT_HW:-vaapi} cargo test -p kt-engine --test export_options t963 -- --nocapture
	cd $(RUST) && cargo run -q -p kt-cli -- ffmpeg --probe-encoders

docker-check:
	@command -v docker > /dev/null || { \
	  echo "make: Docker is required to build Kinetren: https://docs.docker.com/engine/install/"; \
	  exit 1; }

install: ## build if needed, then install into ~/.local (kinetren, kt-cli, menu entry)
	@[ -n "$(STAGEDIR)" ] || $(MAKE) --no-print-directory build
	cd $(DIST)/kinetren-*-linux-*/ && ./install.sh

run: ## start the built kinetren without installing it
	@[ -n "$(STAGEDIR)" ] || { echo "make: nothing built yet — run \`make\` first"; exit 1; }
	"$(STAGEDIR)/kinetren"

test: ## developers: cargo test on the host (needs Rust, clang, libasound2-dev, ffmpeg)
	@command -v cargo > /dev/null || { \
	  echo "make: \`make test\` runs on the host and needs a Rust toolchain, clang/libclang,"; \
	  echo "      pkg-config, libasound2-dev and ffmpeg — see CONTRIBUTING.md"; \
	  exit 1; }
	cd $(RUST) && cargo test --workspace

test-stretch: ## developers: the tests with every background thread 400 ms late to say it rests (rest-is-said D4)
	@command -v cargo-nextest > /dev/null || { echo "make: \`make test-stretch\` needs cargo-nextest"; exit 1; }
	cd $(RUST) && KT_REST_STRETCH_MS=400 cargo nextest run --workspace --no-fail-fast --profile stretch \
	  || { KT_NEXTEST_PROFILE=stretch ./scripts/red.sh; exit 1; }

clean: ## remove the tarball and the container's build directory (keeps the crate cache)
	rm -rf $(DIST) $(RUST)/target/dist-container
