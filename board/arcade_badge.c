/* The ULTIMATE badge under the clock: UMVC2's host_ultimate_fight_draw (ports/port/sdl/ultimate.c) with the board's own library. The two
   models are the last of the fight's file, put there by app/engine/src/title.rs with UMVC2's places and depths: the fighters and the effects that pass in
   front of the vital gauges pass in front of it too. */
#include "player.h"

extern void scr_2d_matrix_set( void ) ;		/* the camera for the front */

void host_ultimate_fight_draw( Float opacity )
{
	int **last = obj_dm00->obj + obj_dm00->cnt ;

	scr_2d_matrix_set() ;
	nlPushMatrix( 0 ) ;
	nlUnitMatrix() ;
	nlObjPutSetFadeColor( 0x03 / 255.0f, 0x05 / 255.0f, 0x19 / 255.0f ) ;
	nlObjPutTrnsl( last[-2], opacity * ( 0xce / 255.0f ) ) ;
	nlObjPutSetFadeColor( bright_work.rate[1], bright_work.rate[2], bright_work.rate[3] ) ;	/* the caller's */
	nlObjPutTrnsl( last[-1], opacity ) ;
	nlPopMatrix( 1 ) ;
}
