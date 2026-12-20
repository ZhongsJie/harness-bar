.PHONY: check format test package run
format:
	xcrun swift-format format -i -r Package.swift src tests packaging/Icon.swift packaging/Installer.swift
check:
	xcrun swift-format lint --strict -r Package.swift src tests packaging/Icon.swift packaging/Installer.swift
	swift build -Xswiftc -warnings-as-errors
	bash -n packaging/build.sh
	bash -n packaging/verify.sh
	plutil -lint packaging/Info.plist
test:
	swift test -Xswiftc -warnings-as-errors
package:
	./packaging/build.sh
	./packaging/verify.sh
run:
	swift run HarnessBar

.PHONY: icon
icon:
	mkdir -p .build/AppIcon.iconset
	swiftc -parse-as-library src/App/Mark.swift packaging/Icon.swift -o .build/draw-icon
	.build/draw-icon .build/AppIcon.iconset
	iconutil -c icns .build/AppIcon.iconset -o packaging/AppIcon.icns
