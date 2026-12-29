! What the converters can ask the app for: app/engine/src/machine.rs, ask(). The values are in the registers already.
	.text
	.macro	ask name, number
	.global	_\name
	.align	2
_\name:
	trapa	#\number
	rts
	nop
	.endm

	ask	part_get, 0
	ask	part_put, 1
	ask	die, 2
	ask	say, 3
	ask	malloc, 4
	ask	free, 5
	ask	realloc, 6
	ask	memcpy, 7
	ask	memmove, 7
	ask	memset, 8
	ask	memcmp, 9
	ask	strlen, 10
	ask	floor, 11
	ask	floorf, 12
	ask	ldexp, 13
