SHELL := /bin/bash

TAURI_MANIFEST := src-tauri/Cargo.toml
TAURI_APP := target/release/bundle/macos/Harness Bar.app
TAURI_DMG_DIR := target/release/bundle/dmg
TAURI_VERSION := $(shell node -p "require('./src-tauri/tauri.conf.json').version")
RUST_HOST := $(shell rustc -vV | sed -n 's/^host: //p')
TAURI_ARCH := $(firstword $(subst -, ,$(RUST_HOST)))
TAURI_DMG := $(TAURI_DMG_DIR)/Harness Bar_$(TAURI_VERSION)_$(TAURI_ARCH).dmg

.PHONY: help install install-codex-hooks test-codex-hooks test-release-packaging dev web-dev build release release-dmg test frontend-test rust-test typecheck fmt-check clean open-release open-dmg

help:
	@printf "Harness Bar development targets\n"
	@printf "\n"
	@printf "  make install       Install Node dependencies with package-lock.json\n"
	@printf "  make install-codex-hooks Install Codex lifecycle hooks for session analytics\n"
	@printf "  make test-codex-hooks Verify the Codex hook installer\n"
	@printf "  make test-release-packaging Verify release packaging order\n"
	@printf "  make dev           Run the Tauri menu bar app in development mode\n"
	@printf "  make web-dev       Run only the Vite frontend dev server\n"
	@printf "  make build         Type-check and build the frontend\n"
	@printf "  make release       Build the signed macOS .app and .dmg bundles\n"
	@printf "  make release-dmg   Rebuild the .dmg from the signed release .app\n"
	@printf "  make test          Run frontend and Rust tests\n"
	@printf "  make rust-test     Run Rust tests only\n"
	@printf "  make frontend-test Run frontend tests only\n"
	@printf "  make typecheck     Run TypeScript type-check only\n"
	@printf "  make fmt-check     Check Rust formatting\n"
	@printf "  make clean         Remove generated build outputs\n"
	@printf "  make open-release  Open the release app bundle\n"
	@printf "  make open-dmg      Open the generated dmg bundle\n"

install:
	npm ci

install-codex-hooks:
	bash scripts/install-codex-hooks.sh

test-codex-hooks:
	bash scripts/test-enrich-codex-hook.sh
	bash scripts/test-install-codex-hooks.sh

test-release-packaging:
	bash scripts/test-release-packaging.sh

dev:
	npm run tauri -- dev

web-dev:
	npm run dev

build:
	npm run build

release:
	npm run tauri -- build --bundles app
	codesign --force --deep --sign - --identifier cn.atomage.harnessbar "$(TAURI_APP)"
	codesign --verify --deep --strict --verbose=2 "$(TAURI_APP)"
	$(MAKE) release-dmg

release-dmg:
	codesign --verify --deep --strict --verbose=2 "$(TAURI_APP)"
	mkdir -p "$(TAURI_DMG_DIR)"
	hdiutil create -volname "Harness Bar" -srcfolder "$(TAURI_APP)" -ov -format UDZO "$(TAURI_DMG)"

test: frontend-test rust-test test-codex-hooks test-release-packaging

frontend-test:
	npm run test

rust-test:
	cargo test --manifest-path $(TAURI_MANIFEST)

typecheck:
	npm run typecheck

fmt-check:
	cargo fmt --manifest-path $(TAURI_MANIFEST) --check

clean:
	rm -rf dist target src-tauri/target

open-release:
	open "$(TAURI_APP)"

open-dmg:
	open "$(TAURI_DMG_DIR)"/*.dmg
