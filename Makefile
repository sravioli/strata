# The checks of CI. Each target is one job of .github/workflows/ci.yml, and CI runs the target,
# so a local run and a CI run are the same commands. `make` runs the fast set (check).
# `make setup` installs every pinned tool into .tools/ and checks for the toolchains.

# The shell of a GitHub Actions run step.
SHELL := bash
.SHELLFLAGS := -eo pipefail -c
MAKEFLAGS += --output-sync=target

TOOLS := $(CURDIR)/.tools
REQ := .github/requirements
LINTERS := .github/linters
BIN := $(TOOLS)/bin
AENEAS := $(TOOLS)/aeneas
PDFBOX_CLASS := $(TOOLS)/pdfbox/classes/PdfboxText.class
MUTOOL := $(TOOLS)/mupdf/bin/mutool
export PATH := $(BIN):$(AENEAS):$(TOOLS)/venv/bin:$(TOOLS)/npm/node_modules/.bin:$(PATH)

# The range of `make commits`. CI sets it to the commits of the pull request.
RANGE ?= origin/main..HEAD

# The compose command of `make l1`: Docker Compose when docker exists (CI), else podman compose.
# Set it to override, for example `make l1 COMPOSE="podman compose"`.
COMPOSE ?= $(if $(shell command -v docker),docker compose,podman compose)
export COMPOSE

.PHONY: check setup tools lint prose rust deny verify sql test-cases l1 corpus l2 test dev web hurl commits secrets clean
.DEFAULT_GOAL := check

check: lint prose test-cases rust

# Toolchains that manage themselves stay out of .tools/: setup only checks for them.
setup: tools $(BIN)/cargo-llvm-cov $(BIN)/cargo-deny $(BIN)/cog $(BIN)/betterleaks $(BIN)/nsjail $(MUTOOL) $(AENEAS)/charon $(PDFBOX_CLASS)
	@$(MUTOOL) -v >/dev/null || { echo "fail: $(MUTOOL) does not run; delete it and run make setup again" >&2; exit 1; }
	@for c in cargo rustup; do command -v $$c >/dev/null || { echo "missing: $$c (make check needs it)" >&2; exit 1; }; done
	@for t in verify:lake l1:$(firstword $(COMPOSE)) sql:psql; do command -v $${t#*:} >/dev/null || echo "warning: no $${t#*:}, so make $${t%%:*} cannot run"; done
	@echo "setup ok"

# The pinned lint and SQL tools (hashes in $(REQ)). Reinstalls when a pin changes.
tools: $(TOOLS)/stamp
$(TOOLS)/stamp: $(REQ)/tools.txt $(REQ)/package.json $(REQ)/package-lock.json
	rm -rf $(TOOLS)/venv $(TOOLS)/npm
	uv venv --quiet $(TOOLS)/venv
	uv pip install --quiet --python $(TOOLS)/venv/bin/python --require-hashes --no-deps -r $(REQ)/tools.txt
	mkdir -p $(TOOLS)/npm
	cp $(REQ)/package.json $(REQ)/package-lock.json $(TOOLS)/npm/
	npm ci --prefix $(TOOLS)/npm --ignore-scripts --no-audit --no-fund --silent
	touch $@

# nsjail has no release binaries: a build of the pinned tag and commit ($(REQ)/tools.env).
# Its build needs g++, make, pkg-config, bison, flex, protobuf and libnl-route-3.
$(BIN)/nsjail: $(REQ)/tools.env scripts/install-nsjail.sh
	@for c in g++ make pkg-config bison flex protoc; do command -v $$c >/dev/null || echo "warning: no $$c, so the build of nsjail can fail" >&2; done
	@pkg-config --exists protobuf libnl-route-3.0 || echo "warning: no protobuf or libnl-route-3.0 headers, so the build of nsjail can fail" >&2
	scripts/install-nsjail.sh $(BIN)

# mutool of `accurate`: a build of the pinned MuPDF archive (tech design 193), not a system package.
$(MUTOOL): $(REQ)/tools.env scripts/install-mupdf.sh
	scripts/install-mupdf.sh $(TOOLS)

# The pinned PDF parsers of tech design 0161: the JRE, the JDK of the build, PDFBox and PDFium.
$(TOOLS)/jre/bin/java: $(REQ)/tools.env scripts/install-parsers.sh
	scripts/install-parsers.sh $(TOOLS)
	touch $@

# The class of PDFBox for `robust`, compiled by the pinned JDK for the pinned JRE.
$(PDFBOX_CLASS): java/PdfboxText.java $(TOOLS)/jre/bin/java
	$(TOOLS)/jdk/bin/javac --release 21 -Xlint:all -Werror -cp $(TOOLS)/pdfbox/pdfbox-app.jar -d $(TOOLS)/pdfbox/classes $<

# The pinned release binaries (URL and SHA-256 in $(REQ)/tools.env).
$(BIN)/%: $(REQ)/tools.env scripts/install-tool.sh
	scripts/install-tool.sh $* $(BIN)

# The pinned Aeneas and Charon (toolchain.env). Charon also needs the nightly CHARON_RUST of toolchain.env.
$(AENEAS)/charon: toolchain.env scripts/install-aeneas.sh
	scripts/install-aeneas.sh $(AENEAS)
	. ./toolchain.env && $@ version | grep -F "$$CHARON_COMMIT"
	touch $@

# Linters get tracked files only, so local drafts and build output stay out.
lint: tools
	git ls-files -z ':(glob)*.md' ':(glob)docs/**/*.md' ':(glob).github/**/*.md' ':(glob)web/**/*.md' \
	  | xargs -0 markdownlint-cli2 --config $(LINTERS)/.markdownlint-cli2.yaml
	git ls-files -z '*.yml' '*.yaml' | xargs -0 yamllint -c $(LINTERS)/.yamllint.yaml
	actionlint
	git ls-files -z '*.toml' | xargs -0 taplo fmt --check
	git ls-files -z 'scripts/*.sh' | xargs -0 -r shellcheck
	python3 scripts/check-no-mupdf-link.py Cargo.lock

# Templates (0000-*) stay out: they hold placeholder text.
prose:
	git ls-files 'docs/tech-design/*.md' 'docs/adr/*.md' | grep -v '/0000-' \
	  | xargs -r python3 .agents/skills/asd-ste100/scripts/ste-lint.py

# L0, with the doc tests. The coverage floor of CONSTRAINTS.md runs in l1, over L0 and L1.
rust: $(MUTOOL)
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
	cargo test --workspace --locked
	scripts/check-toolchain.sh

deny: $(BIN)/cargo-deny
	cargo deny check

# The checks of tech design 0009. Needs Lean (elan) and the nightly CHARON_RUST of toolchain.env.
verify: $(AENEAS)/charon
	scripts/translate.sh --check
	cd lean && lake exe cache get
	python3 scripts/check-proofs.py
	python3 scripts/check-cases.py
	REQUIRE_PROOF_TOOLS=1 python3 -m unittest discover -s scripts/tests

# Every .sql file must apply, in path order, to an empty Postgres (PGHOST, PGUSER).
sql: tools
	files=$$(git ls-files '*.sql' | sort); \
	echo "$$files" | xargs -r sqlfluff lint --dialect postgres; \
	psql -v ON_ERROR_STOP=1 -q -f dev/roles.sql; \
	for f in $$(echo "$$files" | grep -vx dev/roles.sql); do psql -v ON_ERROR_STOP=1 -q -f "$$f"; done

# Each test case ID has a test or a PENDING marker.
test-cases:
	python3 -m unittest discover -s scripts/tests
	python3 scripts/check-test-cases.py

# L1: tests against the services of compose.yaml. The services stay up, so local data stays.
# L0 and L1 run together under coverage. The floor is in CONSTRAINTS.md.
# The tests run in a delegated cgroup (scripts/in-cgroup.sh), for the limits of the sandbox.
# The folders of the parsers (0161, make setup installs them). The input folder of accurate has
# mode 0700.
l1: export STRATA_INPUT_DIR := $(CURDIR)/.strata-dev/l1-input
l1: export STRATA_MUTOOL := $(MUTOOL)
l1: export STRATA_PDFIUM := $(TOOLS)/pdfium
l1: export STRATA_JRE := $(TOOLS)/jre
l1: export STRATA_PDFBOX := $(TOOLS)/pdfbox
l1: $(BIN)/cargo-llvm-cov $(BIN)/nsjail $(MUTOOL)
	$(COMPOSE) up -d --wait
	scripts/dev-services-smoke.sh
	mkdir -p "$$STRATA_INPUT_DIR" && chmod 700 "$$STRATA_INPUT_DIR"
	scripts/in-cgroup.sh cargo llvm-cov --workspace --locked --features strata/testing,strata-tests/l1 \
	  --fail-under-lines 90

# The hostile-input corpus (tech design 0048): the generator builds the files into
# target/hostile-corpus/, then the check runs each one in the sandbox, in a delegated cgroup.
# It needs no service of compose. The parsers and the input folder are those of l1.
corpus: export STRATA_INPUT_DIR := $(CURDIR)/.strata-dev/l1-input
corpus: export STRATA_MUTOOL := $(MUTOOL)
corpus: export STRATA_PDFIUM := $(TOOLS)/pdfium
corpus: export STRATA_JRE := $(TOOLS)/jre
corpus: export STRATA_PDFBOX := $(TOOLS)/pdfbox
corpus: $(BIN)/nsjail $(MUTOOL)
	python3 scripts/hostile-corpus.py
	mkdir -p "$$STRATA_INPUT_DIR" && chmod 700 "$$STRATA_INPUT_DIR"
	cargo build --locked -p strata-extract
	scripts/in-cgroup.sh cargo test --locked -p strata-tests --features corpus --test corpus

# L2: the tests of crates/strata-tests/tests/l2.rs over HTTP, against the processes of make dev.
# The processes stop after the tests, also when a test fails.
l2: $(BIN)/nsjail $(MUTOOL)
	scripts/dev.sh --background
	status=0; cargo test --locked -p strata-tests --features l2 --test l2 || status=$$?; \
	  scripts/dev.sh --stop; \
	  [ $$status = 0 ] || tail -n 40 .strata-dev/api.log .strata-dev/worker.log .strata-dev/strata-dev.log; \
	  exit $$status

# Every test level that exists: the test case check, L0 and L1 (make l1), then L2. L3 has no
# target yet. One after the other, because L1 and L2 share the services and the ports.
test: test-cases
	$(MAKE) l1
	$(MAKE) l2

# The walking skeleton on this machine (scripts/dev.sh). Ctrl-C stops it.
dev: $(BIN)/nsjail $(PDFBOX_CLASS)
	scripts/dev.sh

# The frontend for demonstrations (tech design 0065), next to the processes of make dev.
web:
	scripts/web.sh

# The flow of dev/strata.hurl against the processes of make dev (tech design 0133).
FIXTURE := crates/strata-tests/fixtures/two-pages.pdf
hurl:
	hurl --test --file-root . dev/strata.hurl \
	  --variable base_url=http://127.0.0.1:8080 \
	  --variable acme="$$(target/debug/strata-dev token --tenant acme --sub alice)" \
	  --variable globex="$$(target/debug/strata-dev token --tenant globex --sub alice)" \
	  --variable size="$$(stat -c %s $(FIXTURE))"

commits: $(BIN)/cog
	cog check $(RANGE)

secrets: $(BIN)/betterleaks
	betterleaks git .

# Removes the containers, images and volumes of compose.yaml in each profile, the pinned tools
# (.tools/), and the build and run state. The data of the local services goes with the volumes.
# `make setup` installs the tools again.
clean:
	-$(COMPOSE) --profile observability --profile frontend down --volumes --rmi all --remove-orphans
	rm -rf $(TOOLS) target lean/.lake .strata-dev web/node_modules web/dist web/.astro web/test-results web/playwright-report
