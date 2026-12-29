/* The added stages: what is shared by the code that is always there, the stages' own, and the loader. */
#ifndef ARCADE_STAGES_H
#define ARCADE_STAGES_H
#include "stage_mods.h"
#include "stage_audio.h"

#define ARCADE_STAGES	11
#define STAGE_DRAWN		10	/* of them, those that come up at random: not the training grid */

typedef struct ARCADE_STAGE {
	Uint32	src, size ;				/* the models and the code, for STG_OBJ_ADRS */
	Uint32	tex_src, tex_adrs, tex_size ;	/* the packed textures, for the end of that memory */
	Uint32	tex_dst ;				/* and where they are unpacked: behind the code */
} ARCADE_STAGE ;
extern ARCADE_STAGE arcade_stage_tbl[ARCADE_STAGES] ;

/* the start of such a file: the game's OBJ_FILE, then ours */
typedef struct ARCADE_STAGE_HEAD {
	int		**obj ;
	Sint32	cnt ;
	NLthd	*thd ;
	void	( *set )( void ) ;
	Uint32	*look ;		/* address and value of each word that differs in the other look, ended by 0 */
	Uint32	*extra ;	/* Aomori: the rows of the crowd */
} ARCADE_STAGE_HEAD ;
#define ARCADE_STAGE_FILE	( ( const ARCADE_STAGE_HEAD * )obj_stg )

extern int stage_mod_id ;
extern void arcade_stage_decide( void ) ;
extern const ARCADE_STAGE *arcade_stage_load( void ) ;
extern void arcade_stage_unpack( void ) ;
extern void arcade_stage_set( void ) ;
extern void arcade_stage_draw_set( int on ) ;
#endif
