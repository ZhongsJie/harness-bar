.PHONY: check format test package run hooks
format:
	xcrun swift-format format -i -r Package.swift src tests packaging/Icon.swift packaging/Installer.swift
check:
	xcrun swift-format lint --strict -r Package.swift src tests packaging/Icon.swift packaging/Installer.swift
	swift build -Xswiftc -warnings-as-errors
	bash -n packaging/build.sh packaging/verify.sh .githooks/pre-commit .githooks/commit-msg .githooks/pre-push
	plutil -lint packaging/Info.plist src/App/en.lproj/Localizable.strings src/App/zh-Hans.lproj/Localizable.strings
	python3 scripts/check-docs.py
test:
	swift test -Xswiftc -warnings-as-errors
package:
	./packaging/build.sh
	./packaging/verify.sh
run:
	swift run HarnessBar
hooks:
	git config core.hooksPath .githooks
	chmod +x .githooks/pre-commit .githooks/commit-msg .githooks/pre-push scripts/check-docs.py

.PHONY: icon
icon:
	mkdir -p .build/AppIcon.iconset
	swiftc -parse-as-library src/App/Mark.swift packaging/Icon.swift -o .build/draw-icon
	.build/draw-icon .build/AppIcon.iconset
	iconutil -c icns .build/AppIcon.iconset -o packaging/AppIcon.icns
