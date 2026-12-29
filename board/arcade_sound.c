/* The sounds Ultimate adds, on the cabinet: the added fighters' voices and effects, the added stages' songs and effects. What each move or
   stage asks for is UMVC2's (fighter_audio.c, stage_audio.c, sound.c); the banks and the songs are files of the ROM (app/engine/src/sounds.rs), and
   they play through the arcade's own sound driver and stream player. */
#include "player.h"
#include "naomi.h"
#include "load.h"
#include "fighter_mods.h"
#include "fighter_audio.h"
#include "arcade_sound.h"

extern Sint32 nlsndControlChange( Uint32 Pack, Uint32 MidiCh, Uint32 Command, Sint32 Parameter ) ;
extern void host_stage_audio( int kind ), host_stage_se( int kind, int no, int pan ), host_stage_se_vol( int kind, int no, int vol ) ;
extern void s3lIntr( void ) ;
extern void sound_req( Uint32 code ) ;
extern void stream_req( Sint8 no ), stream_start( void ), s3l_fade_in_set( Uint8 spd ) ;
extern void pl_se_req( PLAYER_WORK *pl_w, Uint8 no ) ;
extern void get_2d_pos( VEC3 *pos, Float *scr ) ;
extern const Sint32 port_tbl[], pl_snd_file_tbl[] ;
extern Uint8 snd_w[] ;
#define SND_PACK	( snd_w + 0x26 )	/* sound.c's SOUND_WORK: for each player work, the first one with its sound pack */

#define SEQ_SE		0xa9
#define CC_PAN2		0x2ab0	/* of what will play next */

/* files of stream_tbl, as app/engine/src/sounds.rs numbers them */
#define FIGHTER_BANKS	0x12c
#define STAGE_SONGS	0x130

/* a test's requests (dev/play_sound.lua finds it by its first word): a song to play instead of the stage's; then what to do and three numbers */
volatile Sint32 arcade_sound_test[6] = { 0x54534554, 0, 0, 0, 0, 0 } ;

/*==============================================================*/
/*			The fighters' banks									*/
/*==============================================================*/
/* a character's sound bank in stream_tbl */
int arcade_sound_file( int id )
{
	return fighter_extra( id ) ? FIGHTER_BANKS + ( id - FIGHTER_FIRST ) / 2 : pl_snd_file_tbl[id] ;
}

/* Where work no's bank is read to on its way to the sound memory: the game's own place, 0x30000 bytes each. The added fighters' banks are bigger,
   so in a fight with one of them the banks lie one behind the other from the same place on: at most 1,844,576 bytes, to 0x0dcc2560. */
Uint32 arcade_sound_adrs( int no, Uint32 adrs )
{
	Uint32 at = 0x0db00000 | ( adrs & 0xe0000000 ) ;
	int i, j, own = 0 ;

	for( i = 0 ; i < 6 ; i ++ ) if( fighter_extra( pl_work[i].load_type ) ) own = 1 ;
	if( !own ) return adrs ;
	for( i = 0 ; i < no ; i ++ ){
		for( j = 0 ; j < i && pl_work[j].load_type != pl_work[i].load_type ; j ++ ) ;
		if( j == i ) at += ( stream_tbl[arcade_sound_file( pl_work[i].load_type )].size + 31 ) & ~31 ;
	}
	return at ;
}

/* his own random numbers: a sound never touches the game's */
static unsigned rnd( void )
{
	static Uint32 x = 0x2545f491 ;

	x ^= x << 13 ;
	x ^= x >> 17 ;
	x ^= x << 5 ;
	return x ;
}

static const FighterSound *sound_for( int work )
{
	const FighterDef *def = host_fighter_def( pl_work[work].load_type ) ;

	return def ? def->sound : 0 ;
}

int host_fighter_audio_ready( int work ){ return sound_for( work ) != 0 ; }

static void play_seq( int work, unsigned seq, int pan )
{
	nlsndControlChange( port_tbl[SND_PACK[work]], 16, CC_PAN2, pan < -64 ? -64 : pan > 63 ? 63 : pan ) ;
	sound_req( seq << 16 | ( FIGHTER_AUDIO_KEY + pl_work[work].load_type - FIGHTER_FIRST ) << 8 | ( SEQ_SE + ( work & 1 ) ) ) ;
}

/* a sound of his CvS2 table */
static void play_row( int work, int no, int pan )
{
	uint8_t seq ;

	if( no >= 0 && sound_for( work )->row( no, &seq ) ) play_seq( work, seq, pan ) ;
}

void host_fighter_se( int work, int no, int pan )
{
	const FighterSound *sound = sound_for( work ) ;
	int common, row = no ;

	if( !sound ) return ;
	if( no >= 0x1000 ) sound->decode( no, rnd(), rnd(), &common, &row ) ;
	play_row( work, row, pan ) ;
}

int host_fighter_frame_se( int work, unsigned code, int pan )
{
	const FighterSound *sound = sound_for( work ) ;
	int common, row, i ;

	if( !sound ) return -1 ;
	sound->decode( code, rnd(), rnd(), &common, &row ) ;
	play_row( work, row, pan ) ;
	if( ( code & 0xf000 ) == 0x1000 && sound->own_common ){
		for( i = 0 ; i < sound->own_commons ; i ++ ) if( sound->own_common[i].number == ( code & 0xff ) ){
			play_seq( work, MAKI_FIRST + i, pan ) ;
			return -1 ;
		}
	}
	return common ;
}

void host_fighter_voice( int work, int what, int pan )
{
	const FighterSound *sound = sound_for( work ) ;

	if( sound ) play_row( work, sound->event( what, rnd() ), pan ) ;
}

int host_fighter_audio_voice( int work, int mvc2_no, int pan, int air )
{
	const FighterSound *sound = sound_for( work ) ;

	if( !sound ) return 0 ;
	play_row( work, sound->voice( mvc2_no, air ), pan ) ;
	return 1 ;
}

/* ---- what UMVC2's sound.c adds for them ---- */
static Sint32 fighter_pan( PLAYER_WORK *pl_w )
{
	Float scr[2] ;
	Sint32 pan ;

	get_2d_pos( &pl_w->pos, scr ) ;
	pan = ( scr[0] + -320.0f ) / 5.0f ;
	if( pan < -64 ) pan = -64 ;
	if( pan > 63 ) pan = 63 ;
	return pan ;
}

/* voice_req's first question: 1 when pl_w is one of them, his voice then asked of his own bank */
int arcade_fighter_voice( PLAYER_WORK *pl_w, Uint8 no )
{
	return host_fighter_work( pl_w->work_no ) && host_fighter_audio_voice( pl_w->work_no, no, fighter_pan( pl_w ), pl_w->pl_stance == STANCE_AIR ) ;
}

/* the two damage cries in turns: 0 for the arcade's own fighters */
int arcade_fighter_hurt( PLAYER_WORK *pl_w )
{
	static Uint8 cry_alt ;

	if( !host_fighter_work( pl_w->work_no ) ) return 0 ;
	return 1 + ( cry_alt ^= 1 ) ;
}

void host_fighter_frame_se_req( PLAYER_WORK *pl_w, Uint16 code )
{
	int common = host_fighter_frame_se( pl_w->work_no, code, fighter_pan( pl_w ) ) ;

	if( common >= 0 ) pl_se_req( pl_w, ( Uint8 )common ) ;
}

int host_fighter_cry( PLAYER_WORK *pl_w, int what )
{
	if( !host_fighter_work( pl_w->work_no ) ) return 0 ;
	host_fighter_voice( pl_w->work_no, what, fighter_pan( pl_w ) ) ;
	return 1 ;
}

void host_fighter_anim_voice( PLAYER_WORK *pl_w, Uint8 group, Uint8 no )
{
	switch( group ){
	case Char_Appear :
		host_fighter_cry( pl_w, FIGHTER_VOICE_ENTRANCE ) ;
		break ;
	case Char_Win :
		host_fighter_cry( pl_w, FIGHTER_VOICE_WIN ) ;
		break ;
	case Char_Extra :
		if( no == 6 ) host_fighter_cry( pl_w, FIGHTER_VOICE_TAUNT ) ;
		break ;
	case Char_Change :
		if( no == 0 ) host_fighter_cry( pl_w, FIGHTER_VOICE_TAG_OUT ) ;
		else if( no == 3 ) host_fighter_cry( pl_w, FIGHTER_VOICE_CALL ) ;
		break ;
	}
}

/*==============================================================*/
/*			The stages' songs									*/
/*==============================================================*/
/* a port of the ROM's stream player (s3lib), as its code has it */
typedef struct S3L_PORT {
	Uint8	head[0x40];		/* the song's head; the added songs keep their volume where a 4th channel's would be */
	Sint16	state;			/* 040: -1 stopped, 0 to 3 filling, 0x10 to 0x13 playing: an odd one reads the right channel next */
	Uint8	unk_42[0x1e];
	Uint32	end;			/* 060: the samples to play */
	Uint32	unk_64[3];
	Uint32	start;			/* 070: the ROM address of the data */
	Uint32	read;			/* 074: of what is read next */
	Sint32	loop;			/* 078 */
	Uint32	size;			/* 07c */
	Uint32	left;			/* 080 */
} S3L_PORT ;
#define SONG_PORT	( ( S3L_PORT * )( 0x0c353f84 + 0x84 ) )	/* the stereo one */
#define HALF		0x2000		/* what it reads at a time */

static Uint32 song_len, song_at ;	/* an added song's bytes in a channel, 0 when another one plays; and where in it the next read is */
static Uint8 fire_turn ;

extern int host_stage_kind( void ) ;
__attribute__(( weak )) int host_stage_kind( void ){ return 0 ; }

/* the number the fight's song has for stream_req */
int arcade_stage_song( int stage )
{
	int kind = stage == STAGE_MOD_BASE ? host_stage_kind() : 0 ;

	if( arcade_sound_test[1] ) return ARCADE_SONG + arcade_sound_test[1] - 1 ;
	if( kind == 10 && ( ++ fire_turn & 1 ) == 0 ) return ARCADE_SONG + 10 ;		/* two songs, in turns from fight to fight */
	if( kind >= 1 && kind <= 10 ) return ARCADE_SONG + kind - 1 ;
	/* Capcom vs. SNK 2's training stage: its song is only on the Dreamcast disc. The arcade's first stage's instead */
	return stage == STAGE_MOD_BASE ? 0 : stage ;
}

/* stream_req's file for a song; the added ones are read by arcade_song_feed */
int arcade_song_file( int no, const Sint32 *tbl )
{
	song_len = 0 ;
	if( no < ARCADE_SONG ) return tbl[no] ;
	no += STAGE_SONGS - ARCADE_SONG ;
	song_len = ( stream_tbl[no].size - 64 ) / 2 - HALF ;
	return no ;
}

/* A frame of the stream player (sound_vsync). It plays a song to its end, stops, and starts again two frames later. An added song has no end for it:
   each read is sent to the right place, over the end to the beginning, and the file is made so that the decoder does not notice. */
void arcade_song_feed( void )
{
	S3L_PORT *p = SONG_PORT ;
	int state = p->state ;

	if( song_len && state >= 0 ){
		if( !state ) song_at = 0 ;
		p->read = p->start + song_at + ( state & 1 ? song_len + HALF : 0 ) ;
		p->left = 0x40000000 ;
		p->end = 0xffffffff ;
	}
	s3lIntr() ;
	if( song_len && state >= 0 && state & 1 && p->state != state ){
		song_at += HALF ;
		if( song_at >= song_len ) song_at -= song_len ;
	}
	if( arcade_sound_test[2] ){
		int a = arcade_sound_test[3], b = arcade_sound_test[4], c = arcade_sound_test[5] ;

		switch( arcade_sound_test[2] ){
		case 1 : host_fighter_se( a, b, c ) ; break ;
		case 2 : host_stage_se( a, b, c ) ; break ;
		case 3 : host_stage_se_vol( a, b, c ) ; break ;
		case 4 : sound_req( a ) ; break ;
		case 5 : nlsndControlChange( a >> 8, a & 255, b, c ) ; break ;
		case 6 : host_stage_audio( a ) ; break ;
		case 7 : if( ( b = host_fighter_frame_se( a, b, c ) ) >= 0 ) sound_req( b << 16 | 0x3ca9 ) ; break ;
		case 8 : play_seq( a, b, c ) ; break ;
		case 10 : stream_req( a ) ; s3l_fade_in_set( 127 ) ; stream_start() ; break ;
		case 11 : song_at = song_len - a * HALF ; break ;
		}
		arcade_sound_test[2] = 0 ;
	}
}

/* the music's volume, 0 to 127: an added song's own level under the game's fades */
int arcade_song_vol( int vol )
{
	return song_len && SONG_PORT->head[0x3d] ? vol * SONG_PORT->head[0x3d] / 127 : vol ;
}
