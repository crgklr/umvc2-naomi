/* What UMVC2's converters use of math.h. C libraries differ in the last bit; here everything is sums and products of doubles, in which IEEE 754
   leaves no freedom. */
#ifndef MATH_H
#define MATH_H

double floor( double x ) ;
float floorf( float x ) ;
double ldexp( double x, int power ) ;
static inline double sqrt( double x ){ return __builtin_sqrt( x ) ; }
static inline float sqrtf( float x ){ return __builtin_sqrtf( x ) ; }
static inline float fabsf( float x ){ return __builtin_fabsf( x ) ; }
static inline double fabs( double x ){ return __builtin_fabs( x ) ; }
static inline float copysignf( float x, float sign ){ return __builtin_copysignf( x, sign ) ; }
static inline float ceilf( float x ){ return -floorf( -x ) ; }
/* a number and none give the number */
static inline float fminf( float x, float y ){ return x < y || y != y ? x : y ; }
static inline float fmaxf( float x, float y ){ return x > y || y != y ? x : y ; }

static inline double exact_wave( double x, int quarter )
{
	static const double hi = 1.57079632679489655800, lo = 6.12323399573676603587e-17 ;	/* a quarter turn, in two parts */
	double n = floor( x / hi + 0.5 ), r = ( x - n * hi ) - n * lo, r2 = r * r, sum, term ;
	int k, q = ( ( long long )n + quarter ) & 3 ;

	term = sum = q & 1 ? 1.0 : r ;
	for( k = q & 1 ? 1 : 2 ; k < 22 ; k += 2 ){ term = -term * r2 / ( double )( k * ( k + 1 ) ) ; sum += term ; }
	return q & 2 ? -sum : sum ;
}
static inline double exact_power( double x )		/* of e */
{
	static const double hi = 6.93147180369123816490e-01, lo = 1.90821492927058770002e-10 ;	/* the logarithm of 2, in two parts */
	double n = floor( x / hi + 0.5 ), r = ( x - n * hi ) - n * lo, sum = 1.0, term = 1.0 ;
	int k ;

	for( k = 1 ; k < 20 ; k ++ ){ term = term * r / ( double )k ; sum += term ; }
	return ldexp( sum, ( int )n ) ;
}
static inline float sinf( float x ){ return ( float )exact_wave( x, 0 ) ; }
static inline float cosf( float x ){ return ( float )exact_wave( x, 1 ) ; }
static inline float expf( float x ){ return ( float )exact_power( x ) ; }
static inline float exp2f( float x ){ return ( float )exact_power( x * 0.69314718055994530942 ) ; }
static inline float hypotf( float x, float y ){ return ( float )sqrt( ( double )x * x + ( double )y * y ) ; }

#endif
