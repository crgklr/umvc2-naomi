/* The stages UMVC2 adds, on the cabinet: which one a fight gets, where its files are, and what its code (src/stg_*.c) asks of UMVC2's PC
   program. Each stage's code is in its own file in the ROM, behind its models, and is loaded with them into the memory every stage uses:
   only this file is there all the time. app/engine/src/stages.rs makes the files. */
#include "player.h"
#include "scr.h"
#include "arcade_stages.h"

#define STG_END_ADRS	0x0DA00000		/* the memory of a stage ends here (app/engine/src/stages.rs) */

/* where each stage is in the ROM and goes in memory: app/engine/src/make.rs writes the numbers in, so they must not be known here */
ARCADE_STAGE arcade_stage_tbl[ARCADE_STAGES] = { { 1 } } ;

/* the kind of the fight's stage (1 to 11, docs/STAGES.md) while stage_no is 11; for the stage's music too */
int stage_mod_id ;
/* a test script's word: 0 none, 1 to 9 the game's own stage and one, 100 and up a kind and 99 */
Sint32 arcade_stage_force ;

static Uint32 used ;	/* the stages already fought on in a one-player game: bits 0 to 7 the game's, from 8 on the kinds from 1 */
static Sint32 next ;	/* the place of the one decided, and one */
static const ARCADE_STAGE *packed ;		/* the stage whose textures have been asked for and are still packed */

int host_stage_kind( void ){ return stage_no == STAGE_MOD_BASE ? stage_mod_id : 0 ; }

/*==============================================================*/
/*			A place among the 18: UMVC2's session_stage_draw	*/
/*==============================================================*/
static int stage_draw( int route, Uint32 roll )
{
	int i, left = 0, pick ;

	for( i = 0 ; i < STAGE_DRAWN ; i ++ ) left += !( used >> ( 8 + i ) & 1 ) ;
	pick = ( int )( roll % ( Uint32 )( 8 + left ) ) - 8 ;
	for( i = 0 ; pick >= 0 && i < STAGE_DRAWN ; i ++ ){
		if( !( used >> ( 8 + i ) & 1 ) && pick -- == 0 ) return 8 + i ;
	}
	for( i = 0 ; i < 8 ; i ++ ){
		if( !( used >> ( ( route + i ) & 7 ) & 1 ) ) return ( route + i ) & 7 ;
	}
	for( i = 0 ; i < STAGE_DRAWN ; i ++ ){
		if( !( used >> ( 8 + i ) & 1 ) ) return 8 + i ;
	}
	return route ;
}

/****************************************************************/
/*			After Capcom's choice (sel_decide.c): a fight with	*/
/*			Abyss keeps its stage. Two people get any of the	*/
/*			eighteen, as by Random in UMVC2's list; in a		*/
/*			one-player game no stage comes twice				*/
/****************************************************************/
void arcade_stage_decide( void )
{
	int two = ( Sys->new_side | Sys->play_side ) == 3 ;

	stage_mod_id = 0 ;
	next = 0 ;
	if( !two && !Sys->stage_cnt ) used = 0 ;
	if( stage_no != 8 ){
		int pick = two ? ( int )( ( Uint32 )nlRand() % ( 8 + STAGE_DRAWN ) ) : stage_draw( stage_no, nlRand() ) ;

		if( !two ) next = pick + 1 ;
		if( pick < 8 ) stage_no = pick ;
		else {
			stage_no = STAGE_MOD_BASE ;
			stage_mod_id = pick - 7 ;
		}
	}
	if( arcade_stage_force > 0 && arcade_stage_force <= 9 ){
		stage_no = arcade_stage_force - 1 ;
		stage_mod_id = 0 ;
	}
	if( arcade_stage_force >= 100 && arcade_stage_force < 100 + ARCADE_STAGES ){
		stage_no = STAGE_MOD_BASE ;
		stage_mod_id = arcade_stage_force - 99 ;
	}
}

/****************************************************************/
/*			As a fight's files are asked for (am_load.c): the	*/
/*			added stage's, or 0									*/
/****************************************************************/
const ARCADE_STAGE *arcade_stage_load( void )
{
	int kind = host_stage_kind() ;

	if( next ) used |= 1 << ( next - 1 ) ;
	next = 0 ;
	packed = kind ? &arcade_stage_tbl[kind - 1] : 0 ;
	return packed ;
}

/*==============================================================*/
/*			Before its textures go to the graphics chip			*/
/*			(tex_load.c), which may be more than once a fight	*/
/*==============================================================*/
extern void Meltw( Uint16 *s, Uint16 *d ) ;
extern void cache_purge( void *adrs, Uint32 size ) ;

void arcade_stage_unpack( void )
{
	const ARCADE_STAGE *s = packed ;

	packed = 0 ;
	if( !s || stage_no != STAGE_MOD_BASE ) return ;
	Meltw( ( Uint16 * )s->tex_adrs, ( Uint16 * )s->tex_dst ) ;
	cache_purge( ( void * )s->tex_dst, STG_END_ADRS - s->tex_dst ) ;
}

/****************************************************************/
/*			The stage's set-up (stage.c): nothing of the game's	*/
/*			own, then the stage's code, which is in memory that	*/
/*			another stage's may have been run from				*/
/****************************************************************/
extern void icache_inv( void ) ;

void arcade_stage_set( void )
{
	fog_work.on = 0 ;
	host_stage_audio( stage_mod_id ) ;
	icache_inv() ;
	ARCADE_STAGE_FILE->set() ;
	stage_work.set_cnt ++ ;
}

/*---- what the stages' code asks for ----*/

void host_stage_warn( const char *what ){ ( void )what ; }
float host_stage_spread( void ){ return 1.0f ; }

/* The arena's two looks take turns. */
int host_stage_osaka_look( void )
{
	static int look ;

	return look ++ & 1 ;
}

/* The words of the models that differ in the stage's other look: London's sky at night. */
int host_stage_london_look( int chosen )
{
	const Uint32 *p = ARCADE_STAGE_FILE->look ;

	if( chosen ) for( ; *p ; p += 2 ) *( Uint32 * )p[0] = p[1] ;
	return chosen != 0 ;
}

/* UMVC2's: things move out from the middle by the same rule in the models and in the code. 2 to the power t, for t from 0 to 1. */
float host_stage_layout_x( float x, float span, float extra )
{
	Float a = x < 0.0f ? -x : x, t = a < span ? a / span : 1.0f, d ;

	d = t * ( 0.69314718f + t * ( 0.24022651f + t * ( 0.05550411f + t * ( 0.00961813f + t * ( 0.00133336f + t * 0.00015469f ) ) ) ) ) ;
	d = extra * ( 0.5f * t + 0.5f * d ) ;
	return x < 0.0f ? x - d : x + d ;
}

/* For the way of London's bus. There is no C library on the cabinet, and the game's own nlAtan256 knows 256 directions only. */
float atan2f( float y, float x )
{
	Float ax = x < 0.0f ? -x : x, ay = y < 0.0f ? -y : y, t, a ;

	if( ax + ay == 0.0f ) return 0.0f ;
	t = ax > ay ? ay / ax : ax / ay ;
	a = t * t ;
	a = t * ( 0.9998660f + a * ( -0.3302995f + a * ( 0.1801410f + a * ( -0.0851330f + a * 0.0208351f ) ) ) ) ;
	if( ay >= ax ) a = 1.5707963f - a ;
	if( x < 0.0f ) a = 3.1415927f - a ;
	return y < 0.0f ? -a : a ;
}

/* A fighter once more, black, half as dark and upside down in the wet roof of Osaka: 35% of its height, and a third of its jump's height
   below the ground, as UMVC2's nl_sprite.c has it. Along the sprite's own sides if it is turned. */
#define SPR_ATTR	( *( Sint32 * )0x0C283054 )		/* sprite.c's spr_attr */

extern int sprite_disp( PLAYER_WORK *w ) ;

void arcade_sprite_reflect( PLAYER_WORK *w, Float ground )
{
	Float feet = nlFloor( w->disp_y ), zx = w->disp_zm_x, zy = w->disp_zm_y, y = w->disp_y, z = w->disp_z, alpha = w->alpha, c, s ;
	Sint32 attr = SPR_ATTR ;
	Sint32 ang = w->disp_ang ;

	c = nlCos( ang ) ; if( c < 0.0f ) c = -c ;
	s = nlSin( ang ) ; if( s < 0.0f ) s = -s ;
	w->disp_zm_y = -zy * ( 0.35f * c + s ) / ( c + s ) ;
	w->disp_zm_x = zx * ( 0.35f * s + c ) / ( c + s ) ;
	w->disp_ang = -ang ;
	w->disp_y = ground + ( ground > feet ? ( ground - feet ) / 3.0f : 0.0f ) ;
	w->disp_z = scr_work.eye[1].z * 0.1f + 40.0f ;
	w->alpha = alpha * 0.5f ;
	SPR_ATTR = attr | NLSPR_FADE ;
	nlObjPutSetFadeColor( 0.0f, 0.0f, 0.0f ) ;
	sprite_disp( w ) ;
	SPR_ATTR = attr ;
	w->disp_zm_x = zx ;
	w->disp_zm_y = zy ;
	w->disp_ang = ang ;
	w->disp_y = y ;
	w->disp_z = z ;
	w->alpha = alpha ;
}
