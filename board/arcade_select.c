/* The added fighters outside a fight. UMVC2's rules (its ef05_card.c, sel_sub.c and fighter_art.c) with the arcade's memory: their pictures are
   files of the ROM, made by app/engine/src/fighters.rs, and those of the select screen wait where its own packed file was. */
#include "arcade_select.h"
#include "load.h"
#include "fighter.h"
#include "maki_moves.h"
#include "vega_moves.h"

extern int file_load( int no, void *adrs, int flag );

/* app/engine/src/fighters.rs: PICTURES */
enum { PIC_FILE, WIN_FILE, SEL_FILE } ;
#define ARCADE_FILE( id, kind )	( 0x300 + ( ( id ) - FIGHTER_FIRST ) / 2 * 4 + ( kind ) )

/* the parts of a fighter's _sel.bin */
enum { STRIP = 0, NAME = 0x8000, STAND = 0xc000, TILE = 0x10800, SEL_SIZE = 0x12800 } ;
#define ART( id )	( ( Uint8 * )TEX_ADRS + ( ( id ) - FIGHTER_FIRST ) / 2 * SEL_SIZE )
#define FACE_TEX	( ( Uint8 * )RAM_ADRS( 0x0cdb0000 ) )	/* sel_sub.c's two */
#define FACE2_TEX	( ( Uint8 * )RAM_ADRS( 0x0cdf0000 ) )
#define TILE_TEX	0x8f0		/* common textures nothing else has: UMVC2's choice */

unsigned arcade_free[2] ;

static void copy( void *to, const void *from, int size )
{
	Uint32 *d = to ; const Uint32 *s = from ;

	for( size /= 4 ; size ; size -- ) *d ++ = *s ++ ;
}

/*==============================================================*/
/*			Their files									*/
/*==============================================================*/
int arcade_picture_file( const Uint16 *tbl, int id )
{
	return ARCADE_FILE( id, tbl == vs_file_tbl ? WIN_FILE : PIC_FILE ) ;
}

unsigned host_fighter_cells( void )
{
	unsigned mask = 0 ;
	int id ;

	for( id = FIGHTER_FIRST ; id < FIGHTER_END ; id ++ ) if( host_fighter_def( id ) ) mask |= fighter_bit( id ) ;
	return mask ;
}

/* The screen's objects come from a pool of 256, and with both players choosing the game itself uses nearly all. An added fighter needs three (the
   tile, its back and its gold frame), so the pool gets three more for each. work_init, which every scene begins with, has just filled it. */
static WORK_BUFF more[FIGHTER_EXTRA_CAPACITY / 2 * 3] __attribute__( ( aligned( 32 ) ) ) ;

void arcade_select_load( void )
{
	int id, i, n = 0 ;

	for( id = FIGHTER_FIRST ; id < FIGHTER_END ; id ++ ){
		if( !host_fighter_def( id ) ) continue ;
		file_load( ARCADE_FILE( id, SEL_FILE ), ART( id ), 1 ) ;
		for( i = 0 ; i < 3 ; i ++ ){
			PLAYER_WORK *w = ( PLAYER_WORK * )&more[n ++] ;

			w->work_prev = 0 ;
			Work_free_end->work_prev = w ;
			Work_free_end = w ;
			Work_free_ctr ++ ;
			work_rest_cnt ++ ;
		}
	}
}

/*==============================================================*/
/*			Their places on the globe						*/
/*==============================================================*/
typedef struct { EF05_CELL cell ; Sint8 turn[4] ; VEC3 pos ; } PLACE ;
static const PLACE place[FIGHTER_EXTRA_CAPACITY] = {
#define X( id, col, row, x, y, z, ax, ay, bx, by )	[id - FIGHTER_FIRST] = { { col, row }, { ax, ay, bx, by }, { x, y, z } },
	FIGHTER_PLACES( X )
#undef X
} ;

const EF05_CELL *arcade_cell( int slot ){ return fighter_extra( slot ) ? &place[slot - FIGHTER_FIRST].cell : &ef05_cell_tbl[slot] ; }
VEC3 *arcade_pos( int slot ){ return fighter_extra( slot ) ? ( VEC3 * )&place[slot - FIGHTER_FIRST].pos : &ef05_pos_tbl[slot] ; }
const Sint8 *arcade_turn( int slot ){ return place[slot - FIGHTER_FIRST].turn ; }

/* Maki and Vega stand beside the other fighters of the two games; Servbot and Roll take the corners. Each swap is its own inverse. */
int sel_globe_slot( int id )
{
	static const Uint8 swap[2][2] = { { PL_MAKI, PL_SERVBOT }, { PL_VEGA, PL_ROLL } } ;
	int i ;

	for( i = 0 ; i < 2 ; i ++ ){
		if( ( id == swap[i][0] || id == swap[i][1] ) && host_fighter_def( swap[i][0] ) ) return id ^ swap[i][0] ^ swap[i][1] ;
	}
	return id ;
}

int sel_grid_character( int col, int row )
{
	int id = ef05_grid_tbl[row][col], i ;

	for( i = 0 ; id < 0 && i < FIGHTER_EXTRA_CAPACITY ; i ++ ){
		if( place[i].cell.col == col && place[i].cell.row == row && host_fighter_def( FIGHTER_FIRST + i ) ) id = FIGHTER_FIRST + i ;
	}
	return id < 0 ? id : sel_globe_slot( id ) ;
}

/*==============================================================*/
/*			Tiles: a model of one group with a strip of		*/
/*			four vertices, as fighter_art.c makes them			*/
/*==============================================================*/
/* Sega's library reads a strip's vertices eight bytes at a time, and the processor stops at such a read that does not begin at a multiple of 8.
   The emulator does not, unless it is built strict (dev/flycast_run.sh, STRICT=1). So each tile has 256 bytes, though it needs 244. */
enum { GROUP = 24, VERTEX = GROUP + 80 + 8, TILE_WORDS = ( VERTEX + 4 * 32 + 4 ) / 4, TILE_STEP = 256 } ;
#define TILES( n )	( ( Uint32 * )( ( Uint8 * )TEX_ADRS + 4 * SEL_SIZE + ( n ) * TILE_STEP ) )	/* after the pictures: four of theirs, and two moved ones */
_Static_assert( TILE_WORDS * 4 <= TILE_STEP && TILE_STEP % 32 == 0 && VERTEX % 8 == 0 && SEL_SIZE % 32 == 0, "the tiles' places" ) ;

int *arcade_tile( int id, const int *like )
{
	int n = ( id - FIGHTER_FIRST ) / 2, i ;
	Uint32 *tile = TILES( n ), *v ;
	NLthd thd[2] = { { 0 } } ;

	copy( tile, like, TILE_WORDS * 4 ) ;
	tile[( GROUP + 32 ) / 4] = 0 ;		/* the first texture of the list below */
	for( i = 0 ; i < 4 ; i ++ ){
		v = &tile[( VERTEX + 32 * i ) / 4] ;
		( ( Float * )v )[6] = i & 2 ? 1.0f - 0.5f / 64 : 0.5f / 64 ;
		/* v's lowest bit is a mark of the strip: it stays */
		*( Float * )&v[7] = i & 1 ? 1.0f - 0.5f / 64 : 0.5f / 64 ;
		v[7] = ( v[7] & ~1 ) | ( ( ( const Uint32 * )like )[( VERTEX + 32 * i ) / 4 + 7] & 1 ) ;
	}
	thd[0].width = thd[0].height = 64 ;
	thd[0].type = 0x101 ;
	thd[0].address = ART( id ) + TILE ;
	nlSetCommonTextureOffset( TILE_TEX + n ) ;
	nlObjPutLoadTexture( ( int * )tile, thd ) ;
	nlSetCommonTextureOffset( 0 ) ;
	return ( int * )tile ;
}

/* The top and bottom rows lean in opposite directions, so a moved tile takes the places and normals of its new row and keeps its picture. */
int *arcade_corner_tile( int slot, const int *like, const int *own )
{
	Uint32 *tile = TILES( slot == PL_VEGA ? 5 : 4 ) ;
	int i ;

	copy( tile, own, TILE_WORDS * 4 ) ;
	for( i = 0 ; i < 4 ; i ++ ) copy( ( Uint8 * )tile + VERTEX + 32 * i, ( const Uint8 * )like + VERTEX + 32 * i, 24 ) ;
	return ( int * )tile ;
}

/*==============================================================*/
/*			The strip, the name and the standing figure		*/
/*==============================================================*/

int arcade_face_set( int pl )
{
	static const Uint8 square[4] = { 0, 1, 4, 5 }, small[8] = { 0, 1, 4, 5, 16, 17, 20, 21 } ;	/* a texture's 64 x 64 and 32 x 32 squares down its left side */
	static const Uint8 column[3] = { 2, 8, 10 } ;	/* the names have the first column, each member's strip one of the others */
	int id = pl_work[pl].load_type, i ;
	Uint8 *tex ;

	if( !fighter_extra( id ) ) return 0 ;
	tex = FACE_TEX + ( pl & 1 ) * 0x20000 ;
	for( i = 0 ; i < 4 ; i ++ ) copy( tex + ( square[i] + column[pl >> 1] ) * 0x2000, ART( id ) + STRIP + i * 0x2000, 0x2000 ) ;
	for( i = 0 ; i < 8 ; i ++ ) copy( tex + small[i] * 0x800, ART( id ) + NAME + i * 0x800, 0x800 ) ;
	return 1 ;
}

static const FighterDef *stand_next[2], *stand_shown[2] ;	/* the figure in each side's buffer, and in its texture */

int arcade_stand_set( int pl )
{
	int id = pl_work[pl].load_type ;

	stand_next[pl & 1] = fighter_extra( id ) ? host_fighter_def( id ) : 0 ;
	if( !fighter_extra( id ) ) return 0 ;
	copy( FACE2_TEX + ( pl & 1 ) * 0x4800, ART( id ) + STAND, 0x4800 ) ;
	return 1 ;
}

void arcade_stand_sent( int side ){ stand_shown[side] = stand_next[side] ; }

/* UMVC2's sel_stance_disp. The textures are sent after the models are listed and before they are drawn. */
void arcade_stand_disp( PLAYER_WORK *w )
{
	int side = w->type ;
	int sending = tex_req_flag && ( side ? tex_req_no == 2 : tex_req_no == 1 || tex_req_no == 3 ) ;
	const FighterDef *def = sending ? stand_next[side] : stand_shown[side] ;

	if( def ){
		/* models 177 and 178 show 184 texels each way on 168 x 215.04; the figure stands on row 211 */
		Float sy = fighter_sprite_scale( def, 0, 0 ) ;
		Float sx = sy * fighter_pixel_aspect( def ) * ( 215.04f / 168.0f ) ;
		Float px = ( 132.5f - 128.0f ) * ( 168.0f / 184.0f ) ;
		Float py = ( 45.0f - 124.5f ) * ( 215.04f / 184.0f ) ;
		Float zoom = sx > sy ? sx : sy ;
		int i ;

		if( side ) px = -px ;
		for( i = 0 ; i < 4 ; i ++ ){
			w->obj_mtx.m[3][i] += px * ( 1.0f - sx ) * w->obj_mtx.m[0][i] + py * ( 1.0f - sy ) * w->obj_mtx.m[1][i] ;
			w->obj_mtx.m[0][i] *= sx ;
			w->obj_mtx.m[1][i] *= sy ;
		}
		if( zoom > 1.0f ) nlSetScaleFactor( zoom ) ;
	}
}
