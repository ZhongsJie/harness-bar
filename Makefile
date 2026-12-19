.PHONY: check format test package run
format:
	xcrun swift-format format -i -r Package.swift src tests
check:
	xcrun swift-format lint --strict -r Package.swift src tests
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
