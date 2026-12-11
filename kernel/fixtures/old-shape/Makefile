# The build reads the status line of NOTES.md and says it.
check:
	python3 -m py_compile src/box.py src/cards.py
	@grep '^Status:' NOTES.md

.PHONY: check
