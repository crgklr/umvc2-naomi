/****************************************************************/
/*			The added stages' polygons, sent in half the room	*/
/****************************************************************/
extern void arcade_stage_draw_set( int on ) ;

/* A model of an added stage has the light of its every corner stored with it. Sega's drawing of such models gives the graphics chip each corner's
   colour as eight floats, 64 bytes a corner. This one sends the same corner in 32 bytes and in two thirds of the instructions, so that these stages,
   which have more corners than Capcom's, do not take the processor longer. nlObjPut_vtxcolbridge jumps to the routine in nl_objput_vtx_mode if there is
   one, before anything is drawn of a group (see libnlobj/nlobjvtx.src for the registers). A group that is not the stage's, that has to be cut in front
   of the camera or that takes light goes back to Sega's. */
extern void ( *nl_objput_vtx_mode )( void ) ;
extern void arcade_stage_corners( void ) ;

void arcade_stage_draw_set( int on )
{
	nl_objput_vtx_mode = on ? arcade_stage_corners : 0 ;
}

/* In: r4 the group's strips, r5 the address in the chip's list, r6 the store queue, r10/r11 where r5 is kept, r12 bit 0 set if it must be cut,
   r1 the caller's frame (the four factors at 0, 24, 28 and 32, nl_or_GP at 40), and fr15 to fr12 on the stack, which stay as they are: their place is used. xmtrx gives (1/w's w, x, y, -). */
asm( "\n\
	.text\n\
	.align 5\n\
	.global _arcade_stage_corners\n\
_arcade_stage_corners:\n\
	mov	r12,r0\n\
	tst	#1,r0\n\
	bf	.Ltheirs\n\
	mov.l	.Lfirst,r2\n\
	cmp/hs	r2,r4\n\
	bf	.Ltheirs\n\
	mov.l	.Llast,r2\n\
	cmp/hs	r2,r4\n\
	bt	.Ltheirs\n\
	mov	r4,r2\n\
	add	#16,r2\n\
	mov.b	@(7,r2),r0		! the first corner: is its colour complete?\n\
	cmp/pl	r0\n\
	bf	.Lours\n\
.Ltheirs:\n\
	mov.l	.Lnormal,r0\n\
	jmp	@r0\n\
	nop\n\
.Lours:\n\
	mov.l	@(40,r1),r13		! its sign: the picture is mirrored\n\
	mov	#0,r7			! 1: the colours are changed\n\
	mov.l	.Lone,r2\n\
	mova	.Lhalf,r0\n\
	fmov	@r0,fr0\n\
	mov.l	.L256,r3\n\
	lds	r3,fpul\n\
	fsts	fpul,fr3\n\
	mov	r1,r14\n\
	mov	r15,r9\n\
	mov	#32,r0\n\
.Lfactor:					! blue, green, red, alpha, as the colour has them from its lowest byte up\n\
	mov.l	@(r0,r14),r3\n\
	cmp/eq	r2,r3\n\
	lds	r3,fpul\n\
	bt/s	1f\n\
	fsts	fpul,fr2\n\
	mov	#1,r7\n\
1:	fmul	fr3,fr2\n\
	fadd	fr0,fr2\n\
	ftrc	fr2,fpul\n\
	sts	fpul,r3\n\
	mov.l	r3,@r9\n\
	add	#4,r9\n\
	tst	r0,r0\n\
	bt/s	2f\n\
	add	#-4,r0\n\
	cmp/eq	#20,r0\n\
	bf	.Lfactor\n\
	bra	.Lfactor\n\
	mov	#0,r0\n\
2:	tst	r7,r7\n\
	bt	3f\n\
	mov.l	@r15,r0			! 2: blue, green and red by the same, not above 1, and alpha not at all: a hyper combo's darkness\n\
	mov	#1,r3\n\
	mov.l	@(4,r15),r1\n\
	shll8	r3\n\
	mov.l	@(8,r15),r2\n\
	cmp/hi	r3,r0\n\
	bt/s	3f\n\
	cmp/eq	r0,r1\n\
	bf/s	3f\n\
	cmp/eq	r0,r2\n\
	bf/s	3f\n\
	mov.l	@(12,r15),r2\n\
	cmp/eq	r3,r2\n\
	bf	3f\n\
	mov	#2,r7\n\
3:	fschg\n\
	bra	.Lprim\n\
	mov.l	@r4+,r0\n\
\n\
	.align 5\n\
.Lprim:					! a strip or a list of triangles, or the end\n\
	cmp/pl	r0\n\
	bt/s	.Lhead\n\
	mov	r0,r1\n\
	fschg\n\
	mov	r0,r8\n\
	mov	r11,r0\n\
	mov.l	r5,@(r0,r10)\n\
	add	#16,r15\n\
	rts\n\
	cmp/pz	r8\n\
.Lhead:\n\
	mov.l	.Lgpwbuf,r9\n\
	and	#64,r0			! smooth\n\
	mov	#-5,r2\n\
	shld	r2,r0\n\
	mov.l	@r9+,r3\n\
	mov	#-51,r2			! without its own smooth bit; the colours are bytes\n\
	and	r2,r3\n\
	or	r0,r3\n\
	mov	r1,r0\n\
	cmp/pz	r13\n\
	bt/s	1f\n\
	and	#3,r0			! which side is seen\n\
	xor	#1,r0\n\
1:	mov	#27,r2\n\
	shld	r2,r0\n\
	mov	#3,r8\n\
	shld	r2,r8\n\
	not	r8,r8\n\
	mov.l	@r9+,r2\n\
	and	r8,r2\n\
	or	r0,r2\n\
	mov.l	r3,@r6\n\
	mov.l	r2,@(4,r6)\n\
	mov.l	@r9+,r2\n\
	mov.l	r2,@(8,r6)\n\
	mov.l	@r9+,r2\n\
	mov.l	r2,@(12,r6)\n\
	pref	@r6\n\
	add	#32,r6\n\
	add	#32,r5\n\
	mov	r1,r0\n\
	mov	#0,r9\n\
	tst	#8,r0\n\
	bt/s	.Lcorner\n\
	mov.l	@r4+,r3\n\
	mov	r3,r9			! triangles: this many times three\n\
	mov	#3,r3\n\
\n\
.Lcorner:\n\
	mov.l	@r4,r0\n\
	mov	r4,r14\n\
	tst	#1,r0\n\
	bf/s	1f\n\
	add	#32,r4\n\
	mov.l	@(4,r14),r14		! it was there before: so far from here\n\
	add	#-24,r4\n\
	add	r4,r14\n\
1:	fmov	@r14+,dr4\n\
	mov	r4,r2\n\
	fmov	@r14,dr6\n\
	add	#32,r2\n\
	fldi1	fr7\n\
	pref	@r2\n\
	mov.l	@(8,r14),r8\n\
	tst	r7,r7\n\
	ftrv	xmtrx,fv4\n\
	add	#16,r14\n\
	fmov	@r14,dr0\n\
	fldi1	fr7\n\
	bf/s	.Lcolour\n\
	fdiv	fr4,fr7\n\
.Lput:\n\
	mov	r6,r0\n\
	mov	#0,r2\n\
	shar	r0			! the last of its strip\n\
	dt	r3\n\
	bt/s	1f\n\
	mov	r6,r1\n\
	mov	r6,r0\n\
1:	mov.l	r2,@(28,r6)\n\
	add	#24,r1\n\
	mov.l	r8,@(24,r6)\n\
	fmul	fr7,fr6\n\
	fmov	dr0,@-r1\n\
	fmul	fr7,fr5\n\
	add	#32,r5\n\
	fmov	dr6,@-r1\n\
	fmov	dr4,@-r1\n\
	mov.l	r0,@r6\n\
	pref	@r6\n\
	bf/s	.Lcorner\n\
	add	#32,r6\n\
	tst	r9,r9\n\
	bt	2f\n\
	dt	r9\n\
	bf/s	.Lcorner\n\
	mov	#3,r3\n\
	bra	.Lprim\n\
	mov.l	@r4+,r0\n\
2:	mov.l	@r4+,r0\n\
	cmp/pl	r0\n\
	bf	.Lprim\n\
	tst	#128,r0			! the same kind goes on without a new head\n\
	bt	.Lprim\n\
	bra	.Lcorner\n\
	mov.l	@r4+,r3\n\
\n\
.Lcolour:				! r8 times the four factors\n\
	mov	r7,r0\n\
	cmp/eq	#2,r0\n\
	bf/s	.Leach\n\
	mov	r8,r0\n\
	mov.l	.Lpair,r2\n\
	mov	r8,r14\n\
	mov.l	@r15,r1\n\
	and	r2,r0\n\
	mul.l	r1,r0\n\
	shlr8	r14\n\
	extu.b	r14,r14\n\
	sts	macl,r0\n\
	mulu.w	r1,r14\n\
	shlr8	r0\n\
	and	r2,r0\n\
	mov	#-1,r1\n\
	sts	macl,r14\n\
	shll16	r1\n\
	shlr8	r14\n\
	shll8	r1\n\
	shll8	r14\n\
	and	r1,r8\n\
	or	r14,r0\n\
	bra	.Lput\n\
	or	r0,r8\n\
.Leach:\n\
	mov.l	r3,@-r15\n\
	mov	#0,r2\n\
	mov.l	r9,@-r15\n\
	mov	#4,r3\n\
	mov	r15,r9\n\
	add	#8,r9\n\
1:	mov.l	@r9,r1\n\
	extu.b	r8,r0\n\
	mul.l	r1,r0\n\
	shlr8	r8\n\
	sts	macl,r0\n\
	mov	#-1,r1\n\
	extu.b	r1,r1\n\
	shlr8	r0\n\
	cmp/hi	r1,r0\n\
	bf	2f\n\
	mov	r1,r0\n\
2:	shll8	r2\n\
	or	r0,r2\n\
	dt	r3\n\
	bf/s	1b\n\
	add	#4,r9\n\
	swap.b	r2,r8\n\
	swap.w	r8,r8\n\
	swap.b	r8,r8\n\
	mov.l	@r15+,r9\n\
	bra	.Lput\n\
	mov.l	@r15+,r3\n\
\n\
	.align 2\n\
.Lfirst:	.long 0x0D82D000\n\
.Llast:	.long 0x0DA00000\n\
.Lone:	.long 0x3F800000\n\
.L256:	.long 0x43800000\n\
.Lhalf:	.long 0x3F000000\n\
.Lpair:	.long 0x00FF00FF\n\
.Lgpwbuf:	.long _gpwbuf\n\
.Lnormal:	.long _nlObjPut_vtxcolbridge + 0x1A\n\
" ) ;
