/* The added fighters outside a fight: their places on the select screen's globe, their pictures and their files (arcade_select.c).
   the changes in board/changes put this after select.h in Capcom's files. */
#ifndef ARCADE_SELECT_H
#define ARCADE_SELECT_H
#include "player.h"
#include "select.h"
#include "fighter_mods.h"

int sel_globe_slot( int id );			/* whose place a fighter has */
int sel_grid_character( int col, int row );	/* who is at a cell, -1 nobody */
const EF05_CELL *arcade_cell( int slot );	/* the game's tables, and past them the added places */
VEC3 *arcade_pos( int slot );
const Sint8 *arcade_turn( int slot );		/* degrees: player 1's two turns, player 2's */
#define sel_globe_cell( id )	( *arcade_cell( sel_globe_slot( id ) ) )
#define sel_globe_pos( id )		( *arcade_pos( sel_globe_slot( id ) ) )

extern unsigned arcade_free[2] ;		/* the added fighters each side can still take, fighter_bit each */

void arcade_select_load( void );		/* reads their pictures, once the select screen's own are unpacked */
int *arcade_tile( int id, const int *like );	/* the globe's tile of an added fighter, shaped like another of its row */
int *arcade_corner_tile( int slot, const int *like, const int *own );	/* and one of the game's own, moved to a corner */
int arcade_face_set( int pl );			/* sel_sub.c's face_tex_set and face2_tex_set for an added fighter; 0 for another */
int arcade_stand_set( int pl );
void arcade_stand_sent( int side );
void arcade_stand_disp( PLAYER_WORK *w );	/* the standing figure at the size the fight draws them */
int arcade_picture_file( const Uint16 *tbl, int id );
#endif
