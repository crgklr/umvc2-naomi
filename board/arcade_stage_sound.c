/* The sounds the added stages' code asks for, by Capcom vs. SNK 2's own numbers (UMVC2's stage_audio.h says what each call means): a kind of stage
   from 1 to 11, the number of the sound, pan 0 to 15, volume 0 to 127. The sounds are in the arcade's common bank under a key of their own
   (app/engine/src/sounds/bank.rs), on three channels it does not use. */
#include "player.h"

extern Sint32 nlsndControlChange( Uint32 Pack, Uint32 MidiCh, Uint32 Command, Sint32 Parameter ) ;
extern Sint32 nlsndSeqRequest( Uint32 Request ) ;
extern void sound_req( Uint32 code ) ;
extern Uint8 snd_w[] ;
#define VOL_MAX		( *( Sint32 * )( snd_w + 0x54 ) )	/* sound.c's SOUND_WORK: the total volume, lower in a quiet attract mode */

#define SEQ_SE		0xa9
#define CC_VOLUME	0x07b0	/* of the channel and what plays on it */
#define CC_VOLUME2	0x27b0	/* of what will play on it */
#define CC_PAN		0x0ab0
#define CC_PAN2		0x2ab0
#define CC_SOUND_OFF	0x78b0
#define STAGE_KEY	0x50
#define STAGE_PORT	1
#define CH_FIRST	11
#define CH_LAST		13
#define PANNED		0x80

static const Uint8 stage_se_ch[] = {	/* each sound's channel, and if it goes where it is told */
	13 | PANNED,														/* Aomori: 8 */
	12 | PANNED, 13 | PANNED, 12 | PANNED, 13 | PANNED,					/* Nairobi: 8 to 11 */
	13 | PANNED,														/* London: 8 */
	13 | PANNED, 13 | PANNED, 13 | PANNED, 13 | PANNED, 13 | PANNED, 13 | PANNED,	/* Barentsburg: 8 to 13 */
	13 | PANNED,														/* New York: 8 */
	13, 13, 13 | PANNED,												/* Osaka: 8 to 10 */
	13 | PANNED, 13 | PANNED, 13 | PANNED, 13 | PANNED,					/* Osaka Storm: 8 to 11 */
	11, 12, 13, 13														/* Burning City: 8 to 11 */
} ;
static const Uint8 stage_se_top[12] = { 0, 0, 1, 1, 5, 5, 6, 12, 13, 16, 20, 24 } ;	/* where each kind's begin; the training stage has none */

static const Uint8 vol_tbl[128] = {		/* CvS2's */
	0x00, 0x01, 0x02, 0x04, 0x0a, 0x0f, 0x14, 0x19, 0x1d, 0x21, 0x25, 0x28, 0x2b, 0x2e, 0x30, 0x32,
	0x34, 0x36, 0x38, 0x3a, 0x3c, 0x3e, 0x40, 0x42, 0x44, 0x45, 0x46, 0x48, 0x49, 0x4a, 0x4b, 0x4c,
	0x4d, 0x4e, 0x4f, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x5b, 0x5c,
	0x5d, 0x5e, 0x5f, 0x5f, 0x60, 0x60, 0x61, 0x61, 0x62, 0x62, 0x63, 0x63, 0x64, 0x64, 0x65, 0x65,
	0x66, 0x66, 0x67, 0x67, 0x68, 0x68, 0x69, 0x69, 0x6a, 0x6a, 0x6b, 0x6b, 0x6c, 0x6c, 0x6d, 0x6d,
	0x6e, 0x6e, 0x6f, 0x6f, 0x70, 0x70, 0x71, 0x71, 0x72, 0x72, 0x73, 0x73, 0x74, 0x74, 0x75, 0x75,
	0x76, 0x76, 0x76, 0x77, 0x77, 0x77, 0x78, 0x78, 0x78, 0x79, 0x79, 0x79, 0x7a, 0x7a, 0x7a, 0x7b,
	0x7b, 0x7b, 0x7c, 0x7c, 0x7c, 0x7d, 0x7d, 0x7d, 0x7e, 0x7e, 0x7e, 0x7e, 0x7f, 0x7f, 0x7f, 0x7f
} ;
static const Sint8 pan_tbl[16] = { -16, -11, -8, -6, -4, -3, -2, -1, 1, 2, 3, 4, 6, 8, 11, 16 } ;

static int stage_se( int kind, int no )		/* the sound's place in the list, -1 for none */
{
	no -= 8 ;
	return kind < 1 || kind > 10 || no < 0 || no >= stage_se_top[kind + 1] - stage_se_top[kind] ? -1 : stage_se_top[kind] + no ;
}

void host_stage_se( int kind, int no, int pan )
{
	int n = stage_se( kind, no ), ch ;

	if( n < 0 ) return ;
	ch = stage_se_ch[n] & 15 ;
	if( stage_se_ch[n] & PANNED ) nlsndControlChange( STAGE_PORT, ch, CC_PAN2, pan_tbl[pan & 15] ) ;
	nlsndControlChange( STAGE_PORT, ch, CC_VOLUME2, VOL_MAX & 127 ) ;
	sound_req( n << 16 | STAGE_KEY << 8 | SEQ_SE ) ;
}

void host_stage_se_pan( int kind, int no, int pan )
{
	int n = stage_se( kind, no ) ;

	if( n >= 0 && stage_se_ch[n] & PANNED ) nlsndControlChange( STAGE_PORT, stage_se_ch[n] & 15, CC_PAN, pan_tbl[pan & 15] ) ;
}

void host_stage_se_vol( int kind, int no, int vol )
{
	int n = stage_se( kind, no ) ;

	if( n >= 0 ) nlsndControlChange( STAGE_PORT, stage_se_ch[n] & 15, CC_VOLUME, vol_tbl[vol & 127] ) ;
}

void host_stage_se_off( int kind )
{
	int ch ;

	( void )kind ;
	for( ch = CH_FIRST ; ch <= CH_LAST ; ch ++ ) nlsndControlChange( STAGE_PORT, ch, CC_VOLUME, 0 ) ;
}

/* a stage begins (stage_set): what the last one left playing ends, and the channels are as at the start */
void host_stage_audio( int kind )
{
	int ch ;

	( void )kind ;
	for( ch = CH_FIRST ; ch <= CH_LAST ; ch ++ ){
		nlsndSeqRequest( STAGE_PORT << 24 | CC_SOUND_OFF | ( ch - 1 ) ) ;
		nlsndControlChange( STAGE_PORT, ch, CC_VOLUME, 127 ) ;
		nlsndControlChange( STAGE_PORT, ch, CC_PAN, 0 ) ;
	}
}
