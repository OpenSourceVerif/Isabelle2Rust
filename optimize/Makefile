.PHONY: test acceptance bootstrap bootstrap-from-theories

test:
	cargo +1.94.0 test --all-targets --locked --offline

acceptance:
	python3 tests/acceptance.py --seed 7649 --cases 120
	python3 tests/acceptance.py --seed 20261203 --cases 120

bootstrap:
	@test -n "$(WORK)" || { echo 'usage: make bootstrap WORK=/path/to/new-directory'; exit 1; }
	python3 ../scripts/bootstrap-stage2.py "$(WORK)"

bootstrap-from-theories:
	@test -n "$(WORK)" || { echo 'usage: make bootstrap-from-theories WORK=/path/to/new-directory'; exit 1; }
	python3 ../scripts/bootstrap-stage2.py "$(WORK)" --from-theories
