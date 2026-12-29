/* What Capcom's compiler had built in, for the homebrew GCC on the board itself. UMVC2's port_prefix.h does the same for a PC. */
#ifndef ARCADE_PREFIX_H
#define ARCADE_PREFIX_H

/* c + a * b in one instruction with one rounding, where UMVC2's lists say Capcom's code has it. The operands in the order Capcom's take. */
#define FMAC( a, b, c )	__extension__ ( { float fmac_a = ( a ) ; float fmac_b = ( b ) ; __builtin_fmaf( fmac_a, fmac_b, ( c ) ) ; } )
#define _builtin_sqrtf( x )	__builtin_sqrtf( x )
#define _builtin_fabsf( x )	__builtin_fabsf( x )

/* disp.c's part of the badge. rd_hud_obj tells a PC's renderer which models are the HUD */
extern int ultimate_active( void ) ;
extern void host_ultimate_fight_draw( float opacity ) ;
#define rd_hud_obj( begin )

#endif
