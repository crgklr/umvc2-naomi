/* What the burning city's code (src/stg_fire.c) asks of UMVC2's stage_fill_fire.c, whose drawing is already in the models here
   (app/engine/src/stages/reduce.rs): where the buildings' flames and signs went with them, and the sliding sky. In the stage's own file. */
#include "player.h"
#include "arcade_stages.h"

/* the anchor of each building, and how far it is moved out: models 30 to 35, then the temple (37) */
static const struct { Float x, z, k ; } anchor[7] = {
	{ -920.0f, -1800.0f, 0.2f }, { -1000.0f, -4500.0f, 0.2f }, { -1040.0f, -6800.0f, 0.2f }, { -1240.0f, -9000.0f, 0.2f },
	{ 560.0f, -700.0f, 0.77f }, { 1350.0f, -9000.0f, 0.76f }, { 130.0f, -18500.0f, 0.2f },
} ;

float host_stage_fire_offset( int model, float z, int flame )
{
	Float x = anchor[model == 37 ? 6 : model - 30].x, d = 772.0f - anchor[model == 37 ? 6 : model - 30].z ;

	x = host_stage_layout_x( x, 0.5f * d, anchor[model == 37 ? 6 : model - 30].k * d ) - x ;
	return flame ? x * ( ( 772.0f - z ) / d ) : x ;
}

/* The sky is model 1: every vertex of its own is moved by what came since the last time. */
void host_stage_fire_scroll( float u )
{
	static Float now ;
	Uint32 *group = ( Uint32 * )obj_stg->obj[1] + 6 ;
	Float by = u - now ;

	now = u ;
	if( by == 0.0f ) return ;
	while( group[0] ){
		Uint32 *p = group + 20, *end = p + group[19] / 4 ;

		while( p < end ){
			Uint32 n = p[0] & 8 ? p[1] * 3 : p[1] ;

			for( p += 2 ; n ; n -- ){
				if( p[0] & 1 ){
					( ( Float * )p )[6] += by ;
					p += 8 ;
				}
				else p += 2 ;
			}
		}
		group = end ;
	}
}
