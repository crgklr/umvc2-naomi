/* The rules of a cabinet: always Ultimate, but for a fight with Abyss, which UMVC2 keeps as in the original. Teams always have three. */
#include "player.h"
#include "team_match.h"

static int boss;

int session_rules(void) { return RULE_ULTIMATE; }
int session_mode(void) { return HOME_ARCADE; }
int ultimate_active(void) { return !boss; }
void session_set_boss(int on) { boss = !!on; }
void session_end(void) { boss = 0; }

int team_size(int side) { (void)side; return 3; }
int team_has_slot(int side, int slot) { (void)side; return slot < 3; }
int team_call_allowed(int side, int id, int type) { (void)side; (void)id; (void)type; return 1; }
