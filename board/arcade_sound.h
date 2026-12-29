/* What arcade_sound.c answers to Capcom's sound.c, am_load.c and s_play.c */
#ifndef ARCADE_SOUND_H
#define ARCADE_SOUND_H
#define ARCADE_SONG	0x20		/* stream_req's numbers from here on: the added songs */
#define MAKI_FIRST	49			/* the first sequence of Capcom vs. SNK 2's common sounds in her bank (converters/fighter_sound.c) */
#ifndef STAGE_MOD_BASE
#define STAGE_MOD_BASE	11			/* stage_mods.h: stage_no of an added stage */
#endif
extern int arcade_sound_file( int id ) ;
extern Uint32 arcade_sound_adrs( int no, Uint32 adrs ) ;
extern int arcade_fighter_voice( PLAYER_WORK *pl_w, Uint8 no ) ;
extern int arcade_fighter_hurt( PLAYER_WORK *pl_w ) ;
extern int arcade_stage_song( int stage ) ;
extern int arcade_song_file( int no, const Sint32 *tbl ) ;
extern int arcade_song_vol( int vol ) ;
extern void arcade_song_feed( void ) ;
#endif
