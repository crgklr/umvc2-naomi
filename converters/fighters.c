/* What the app makes of UMVC2's fighters, with UMVC2's own code. Which there are, and what each needs, is in their profiles, UMVC2's
   ports/port/sdl/NAME.c, which are compiled as they are; compile/converters.rs writes the list of them into fighter_catalog.inc, as UMVC2's own
   build does. A fighter is named by their number in UMVC2, and their files by their names on the Dreamcast disc. */
#define MVC2_DC 1
#include "fighter_art.c"	/* whole, for the names in it */
#include "fighter_audio.h"
#include "parts.h"
#include <stdio.h>

#define FIGHTER( key )	extern const FighterDef key##_fighter ;
#include "fighter_catalog.inc"
#undef FIGHTER
#define FIGHTER( key )	&key##_fighter,
static const FighterDef *const all[] = {
#include "fighter_catalog.inc"
} ;
enum { COUNT = sizeof( all ) / sizeof( all[0] ) } ;

const FighterDef *host_fighter_def( int id ){ int i ; for( i = 0 ; i < COUNT ; i ++ ) if( all[i]->id == id ) return all[i] ; return 0 ; }
static const FighterDef *fighter( int id )
{
	const FighterDef *def = host_fighter_def( id ) ;
	if( !def ) die( "no such number", "a fighter" ) ;
	return def ;
}

/* Out: fighters, a line for each with their number, key and name, the names of their files with what sizes they have to be, and how many of the
   other game's common sounds they bring with them. */
void fighter_list( void )
{
	static char out[4096] ;
	int i, n = 0 ;

	for( i = 0 ; i < COUNT ; i ++ ){
		const FighterDef *d = all[i] ;
		if( !d->art || !d->build || !d->face_file ) die( "their profile lacks something", d->key ) ;
		n += snprintf( out + n, sizeof( out ) - n, "%d\t%s\t%s\t%s\t%d\t%s\t%d\t%s\t%d\t%s\t%s\t%d\n", d->id, d->key, d->name, d->files[0].name, ( int )d->files[0].size,
			d->files[1].name, ( int )d->files[1].size, d->files[2].name, ( int )d->files[2].size, d->face_file, d->sound ? d->sound->file : "-", d->sound ? d->sound->own_commons : 0 ) ;
		if( n >= ( int )sizeof( out ) ) die( "too long", "the list" ) ;
	}
	part_put( "fighters", out, n ) ;
}

/*---- a fighter's data, in the Dreamcast game's layout, out of the three files with their moves, hits and drawings. Out: image ----*/
void fighter_image( int id )
{
	static uint8_t out[FIGHTER_IMAGE_MAX] ;
	const FighterDef *def = fighter( id ) ;
	FighterSrc src ;
	FighterStats st = { 0 } ;
	char err[200] = "" ;

	if( !( src.pak = part_get( def->files[0].name, &src.pak_size ) ) || !( src.tbl = part_get( def->files[1].name, &src.tbl_size ) )
		|| !( src.hit = part_get( def->files[2].name, &src.hit_size ) ) ) die( "a file is missing", def->key ) ;
	if( def->build( &src, out, sizeof( out ), &st, err, sizeof( err ) ) || fighter_pack_check( out, st.size, err, sizeof( err ) ) ) die( err, def->key ) ;
	part_put( "image", out, st.size ) ;
}

/*---- a fighter's sounds: their bank with a key of its own, at the level of the game's other fighters, and behind their own sounds those that they
   take from the common bank of Capcom vs. SNK 2. In: bank, common. Out: bank; first, the number of the first one of those ----*/
void fighter_sound( int id )
{
	enum { MORE = 96 * 1024 } ;
	const FighterDef *def = fighter( id ) ;
	const FighterSound *sound = def->sound ;
	size_t size, common_size ;
	const uint8_t *in, *common ;
	uint8_t *bank, *more ;
	int first = 0 ;

	if( !sound ) die( "no sounds", def->key ) ;
	if( !( in = part_get( "bank", &size ) ) || !( common = part_get( "common", &common_size ) ) ) die( "a file is missing", def->key ) ;
	if( !( bank = malloc( size ) ) || !( more = malloc( size + MORE ) ) ) die( "no memory", def->key ) ;
	memcpy( bank, in, size ) ;
	if( !fighter_audio_pack_prepare_from( bank, size, sound->source_key, FIGHTER_AUDIO_KEY + id - FIGHTER_FIRST, FIGHTER_AUDIO_DOWN ) ) die( "not the bank it should be", def->key ) ;
	if( sound->own_common ){
		size = fighter_audio_pack_add( bank, size, common, common_size, sound->own_common, sound->own_commons, more, size + MORE, &first ) ;
		if( !size ) die( "the sounds of the common bank do not go in", def->key ) ;
		bank = more ;
	}
	part_put( "bank", bank, size ) ;
	part_put( "first", &first, 4 ) ;
}

/*---- a fighter's pictures. In: their files; the first pictures of five fighters of the game (UMVC2 takes the letters of the life bar from them),
   under their names on the disc; names, the select screen's unpacked name pictures; edge, the first texel of the globe's texture. Out:
       hud      32 x 32 each: three faces for the life bars, and the name
       cut_in   the hyper combo's picture
       versus   the picture before a fight
       win      the ranking's picture, 256 x 256 texels of 4 bits each for opacity, red, green and blue
       select   the select screen's: strip, name, standing figure, globe tile (board/arcade_select.c) ----*/

/* fighter_art.c's host */
int nl_tex_offset, rd_discard ;
static const uint16_t *tile_pixels ;
void nlSetCommonTextureOffset( int ofs ){ nl_tex_offset = ofs ; }
int nlObjPutLoadTexture( int *obj, const void *thd ){ tile_pixels = ( ( const TILE_THD * )thd )->address ; return 0 ; }
void rd_quad( const RD_STATE *s, const RD_VTX *v ){}
long host_fighter_file_size( int id, const char *name ){ size_t n ; return part_get( name, &n ) ? ( long )n : -1 ; }
long dc_gd_read_file( const char *name, void *buf, long max )
{
	size_t n ; const uint8_t *p = part_get( name, &n ) ;
	if( !p || n > ( size_t )max ) return -1 ;
	memcpy( buf, p, n ) ;
	return ( long )n ;
}
long host_fighter_file_read( int id, const char *name, void *buf, long max ){ return dc_gd_read_file( name, buf, max ) ; }

void select_art( int id )
{
	static const struct { const char *name ; int words ; } parts[3] = { { "hud", 0x1000 }, { "cut_in", 0x2400 }, { "versus", 0xc00 } } ;
	static uint16_t words[0x10000] ;
	static uint8_t tex[0x20000], sel[0x12800] ;
	static uint32_t like[( END + 4 ) / 4] ;		/* the smallest tile fighter_art.c takes for one */
	const FighterDef *def = fighter( id ) ;
	const FighterPictures *art = def->art ;
	const uint8_t *names, *edge ;
	const int32_t *pic ;
	size_t names_size, edge_size ;
	int n, y ;

	if( !( names = part_get( "names", &names_size ) ) || names_size != 0x100000 || !( edge = part_get( "edge", &edge_size ) ) || edge_size != 2 ) die( "a file is missing", def->key ) ;

	art->begin( id ) ;
	if( !( pic = art->picture( id ) ) ) die( "no pictures", def->key ) ;
	for( n = 0 ; n < 3 ; n ++ ){
		if( stage_pack_unpack( ( const uint8_t * )pic + pic[n], 0x20000, words, 0x10000, 0 ) != parts[n].words ) die( "a part of another size", def->key ) ;
		part_put( parts[n].name, words, 2 * parts[n].words ) ;
	}
	if( !art->win( id, words ) ) die( "no ranking picture", def->key ) ;
	part_put( "win", words, sizeof( words ) ) ;

	art->face( id, tex, 0 ) ;		/* four squares of 64 x 64 down the left side */
	for( y = 0 ; y < 4 ; y ++ ) memcpy( sel + y * 0x2000, tex + 2 * spread( y * 64 ), 0x2000 ) ;
	memset( tex, 0, sizeof( tex ) ) ;
	if( !art->name( id, names, tex ) ) die( "no name", def->key ) ;
	for( y = 0 ; y < 8 ; y ++ ) memcpy( sel + 0x8000 + y * 0x800, tex + 2 * spread( y * 32 ), 0x800 ) ;	/* and eight of 32 x 32 */
	if( !art->small( id, sel + 0xc000 ) ) die( "no standing figure", def->key ) ;
	like[GROUP / 4] = 1 ; like[GROUP / 4 + 19] = END - STRIP ; like[STRIP / 4] = 22 ; like[STRIP / 4 + 1] = 4 ;
	if( !art->tile( id, ( const int * )like, edge ) || !tile_pixels ) die( "no tile", def->key ) ;
	memcpy( sel + 0x10800, tile_pixels, 0x2000 ) ;
	part_put( "select", sel, sizeof( sel ) ) ;
}
