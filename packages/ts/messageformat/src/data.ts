// `crates/lunarlight-messageformat/data/locales.txt`, which every implementation reads: what this
// package uses of CLDR, which Unicode releases under the Unicode License V3. The README beside the
// file says what its lines hold, and a test holds this to it. Take a newer CLDR there, and copy the
// file in here whole.

/**
 * The plural rules of each language, with their samples, its percentages, the digits, signs and
 * groups of its numbers, and its lists.
 */
export const LOCALES: string =
    'cldr;49\n' +
    'cardinal;af an asa az bal bem bez bg brx ce cgg chr ckb dv ee el eo eu fo fur gsw ha haw hu jgo jmc ka kaj kcg kk kkj kl ks ksb ku ky lb lg mas mgo ml mn mr nah nb nd ne nn nnh no nr ny nyn om or os pap ps rm rof rwk saq sd sdh seh sn so sq ss ssy st syr ta te teo tig tk tn tr ts ug uz ve vo vun wae xh xog;one 1/1.0,1.00,1.000,1.0000 n=1;other 0,2~16,100,1000,10000,100000,1000000\u2026/0.0~0.9,1.1~1.6,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;ak bho csw guw ln mg nso pa ti wa;one 0,1/0.0,1.0,0.00,1.00,0.000,1.000,0.0000,1.0000 n=0..1;other 2~17,100,1000,10000,100000,1000000\u2026/0.1~0.9,1.1~1.7,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;am as bn doi fa gu hi kn kok pcm tg vi zu;one 0,1/0.0~1.0,0.00~0.04 i=0|n=1;other 2~17,100,1000,10000,100000,1000000\u2026/1.1~2.6,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;ar ars;zero 0/0.0,0.00,0.000,0.0000 n=0;one 1/1.0,1.00,1.000,1.0000 n=1;two 2/2.0,2.00,2.000,2.0000 n=2;few 3~10,103~110,1003\u2026/3.0,4.0,5.0,6.0,7.0,8.0,9.0,10.0\u2026 n%100=3..10;many 11~26,111,1011\u2026/11.0,12.0,13.0,14.0,15.0,16.0,17.0,18.0\u2026 n%100=11..99;other 100~102,200~202,300~302,400~402,500~502,600,1000,10000\u2026/0.1~0.9,1.1~1.7,10.1,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;ast de en et fi fy ia ie io lij nl sc sv sw ur yi;one 1/ i=1&v=0;other 0,2~16,100,1000,10000,100000,1000000\u2026/0.0~1.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;be;one 1,21,31,41,51,61,71,81\u2026/1.0,21.0,31.0,41.0,51.0,61.0,71.0,81.0\u2026 n%10=1&n%100!=11;few 2~4,22~24,32~34,42~44,52~54,62,102,1002\u2026/2.0,3.0,4.0,22.0,23.0,24.0,32.0,33.0\u2026 n%10=2..4&n%100!=12..14;many 0,5~19,100,1000,10000,100000,1000000\u2026/0.0,5.0,6.0,7.0,8.0,9.0,10.0,11.0\u2026 n%10=0|n%10=5..9|n%100=11..14;other /0.1~0.9,1.1~1.7,10.1,100.1,1000.1\u2026\n' +
    'cardinal;blo cv ksh;zero 0/0.0,0.00,0.000,0.0000 n=0;one 1/1.0,1.00,1.000,1.0000 n=1;other 2~17,100,1000,10000,100000,1000000\u2026/0.1~0.9,1.1~1.7,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;und;other 0~15,100,1000,10000,100000,1000000\u2026/0.0~1.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;br;one 1,21,31,41,51,61,81,101\u2026/1.0,21.0,31.0,41.0,51.0,61.0,81.0,101.0\u2026 n%10=1&n%100!=11,71,91;two 2,22,32,42,52,62,82,102\u2026/2.0,22.0,32.0,42.0,52.0,62.0,82.0,102.0\u2026 n%10=2&n%100!=12,72,92;few 3,4,9,23,24,29,33,34\u2026/3.0,4.0,9.0,23.0,24.0,29.0,33.0,34.0\u2026 n%10=3..4,9&n%100!=10..19,70..79,90..99;many 1000000\u2026/1000000.0,1000000.00,1000000.000,1000000.0000\u2026 n!=0&n%1000000=0;other 0,5~8,10~20,100,1000,10000,100000\u2026/0.0~0.9,1.1~1.6,10.0,100.0,1000.0,10000.0,100000.0\u2026\n' +
    'cardinal;bs hr sh sr;one 1,21,31,41,51,61,71,81\u2026/0.1,1.1,2.1,3.1,4.1,5.1,6.1,7.1\u2026 v=0&i%10=1&i%100!=11|f%10=1&f%100!=11;few 2~4,22~24,32~34,42~44,52~54,62,102,1002\u2026/0.2~0.4,1.2~1.4,2.2~2.4,3.2~3.4,4.2~4.4,5.2,10.2,100.2\u2026 v=0&i%10=2..4&i%100!=12..14|f%10=2..4&f%100!=12..14;other 0,5~19,100,1000,10000,100000,1000000\u2026/0.0,0.5~1.0,1.5~2.0,2.5~2.7,10.0,100.0,1000.0,10000.0\u2026\n' +
    'cardinal;ca gl it lld pt-ao pt-ch pt-cv pt-fr pt-gq pt-gw pt-lu pt-mo pt-mz pt-pt pt-st pt-tl scn vec;one 1/ i=1&v=0;many 1000000\u2026/\u2026 e=0&i!=0&i%1000000=0&v=0|e!=0..5;other 0,2~16,100,1000,10000,100000\u2026/0.0~1.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;ceb fil tl;one 0~3,5,7,8,10~13,15,17,18\u2026/0.0~0.3,0.5,0.7,0.8,1.0~1.3,1.5,1.7,1.8\u2026 v=0&i=1,2,3|v=0&i%10!=4,6,9|v!=0&f%10!=4,6,9;other 4,6,9,14,16,19,24,26\u2026/0.4,0.6,0.9,1.4,1.6,1.9,2.4,2.6\u2026\n' +
    'cardinal;cs sk;one 1/ i=1&v=0;few 2~4/ i=2..4&v=0;many /0.0~1.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026 v!=0;other 0,5~19,100,1000,10000,100000,1000000\u2026/\n' +
    'cardinal;cy;zero 0/0.0,0.00,0.000,0.0000 n=0;one 1/1.0,1.00,1.000,1.0000 n=1;two 2/2.0,2.00,2.000,2.0000 n=2;few 3/3.0,3.00,3.000,3.0000 n=3;many 6/6.0,6.00,6.000,6.0000 n=6;other 4,5,7~20,100,1000,10000,100000,1000000\u2026/0.1~0.9,1.1~1.7,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;da;one 1/0.1~1.6 n=1|t!=0&i=0,1;other 0,2~16,100,1000,10000,100000,1000000\u2026/0.0,2.0~3.4,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;dsb hsb;one 1,101,201,301,401,501,601,701\u2026/0.1,1.1,2.1,3.1,4.1,5.1,6.1,7.1\u2026 v=0&i%100=1|f%100=1;two 2,102,202,302,402,502,602,702\u2026/0.2,1.2,2.2,3.2,4.2,5.2,6.2,7.2\u2026 v=0&i%100=2|f%100=2;few 3,4,103,104,203,204,303,304\u2026/0.3,0.4,1.3,1.4,2.3,2.4,3.3,3.4\u2026 v=0&i%100=3..4|f%100=3..4;other 0,5~19,100,1000,10000,100000,1000000\u2026/0.0,0.5~1.0,1.5~2.0,2.5~2.7,10.0,100.0,1000.0,10000.0\u2026\n' +
    'cardinal;es;one 1/1.0,1.00,1.000,1.0000 n=1;many 1000000\u2026/\u2026 e=0&i!=0&i%1000000=0&v=0|e!=0..5;other 0,2~16,100,1000,10000,100000\u2026/0.0~0.9,1.1~1.6,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;ff hy kab;one 0,1/0.0~1.5 i=0,1;other 2~17,100,1000,10000,100000,1000000\u2026/2.0~3.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;fr pt;one 0,1/0.0~1.5 i=0..1;many 1000000\u2026/\u2026 e=0&i!=0&i%1000000=0&v=0|e!=0..5;other 2~17,100,1000,10000,100000\u2026/2.0~3.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;ga;one 1/1.0,1.00,1.000,1.0000 n=1;two 2/2.0,2.00,2.000,2.0000 n=2;few 3~6/3.0,4.0,5.0,6.0,3.00,4.00,5.00,6.00\u2026 n=3..6;many 7~10/7.0,8.0,9.0,10.0,7.00,8.00,9.00,10.00\u2026 n=7..10;other 0,11~25,100,1000,10000,100000,1000000\u2026/0.0~0.9,1.1~1.6,10.1,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;gd;one 1,11/1.0,11.0,1.00,11.00,1.000,11.000,1.0000 n=1,11;two 2,12/2.0,12.0,2.00,12.00,2.000,12.000,2.0000 n=2,12;few 3~10,13~19/3.0,4.0,5.0,6.0,7.0,8.0,9.0,10.0\u2026 n=3..10,13..19;other 0,20~34,100,1000,10000,100000,1000000\u2026/0.0~0.9,1.1~1.6,10.1,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;gv;one 1,11,21,31,41,51,61,71\u2026/ v=0&i%10=1;two 2,12,22,32,42,52,62,72\u2026/ v=0&i%10=2;few 0,20,40,60,80,100,120,140\u2026/ v=0&i%100=0,20,40,60,80;many /0.0~1.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026 v!=0;other 3~10,13~19,23,103,1003\u2026/\n' +
    'cardinal;he;one 1/0.0~0.9,0.00~0.05 i=1&v=0|i=0&v!=0;two 2/ i=2&v=0;other 0,3~17,100,1000,10000,100000,1000000\u2026/1.0~2.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;is;one 1,21,31,41,51,61,71,81\u2026/0.1,1.0,1.1,2.1,3.1,4.1,5.1,6.1\u2026 t=0&i%10=1&i%100!=11|t%10=1&t%100!=11;other 0,2~16,100,1000,10000,100000,1000000\u2026/0.0,0.2~0.9,1.2~1.8,10.0,100.0,1000.0,10000.0,100000.0\u2026\n' +
    'cardinal;iu naq sat se sma smi smj smn sms;one 1/1.0,1.00,1.000,1.0000 n=1;two 2/2.0,2.00,2.000,2.0000 n=2;other 0,3~17,100,1000,10000,100000,1000000\u2026/0.0~0.9,1.1~1.6,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;kw;zero 0/0.0,0.00,0.000,0.0000 n=0;one 1/1.0,1.00,1.000,1.0000 n=1;two 2,22,42,62,82,102,122,142\u2026/2.0,22.0,42.0,62.0,82.0,102.0,122.0,142.0\u2026 n%100=2,22,42,62,82|n%1000=0&n%100000=1000..20000,40000,60000,80000|n!=0&n%1000000=100000;few 3,23,43,63,83,103,123,143\u2026/3.0,23.0,43.0,63.0,83.0,103.0,123.0,143.0\u2026 n%100=3,23,43,63,83;many 21,41,61,81,101,121,141,161\u2026/21.0,41.0,61.0,81.0,101.0,121.0,141.0,161.0\u2026 n!=1&n%100=1,21,41,61,81;other 4~19,100,1004,1000000\u2026/0.1~0.9,1.1~1.7,10.0,100.0,1000.1,1000000.0\u2026\n' +
    'cardinal;lag;zero 0/0.0,0.00,0.000,0.0000 n=0;one 1/0.1~1.6 i=0,1&n!=0;other 2~17,100,1000,10000,100000,1000000\u2026/2.0~3.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;lt;one 1,21,31,41,51,61,71,81\u2026/1.0,21.0,31.0,41.0,51.0,61.0,71.0,81.0\u2026 n%10=1&n%100!=11..19;few 2~9,22~29,102,1002\u2026/2.0,3.0,4.0,5.0,6.0,7.0,8.0,9.0\u2026 n%10=2..9&n%100!=11..19;many /0.1~0.9,1.1~1.7,10.1,100.1,1000.1\u2026 f!=0;other 0,10~20,30,40,50,60,100,1000\u2026/0.0,10.0,11.0,12.0,13.0,14.0,15.0,16.0\u2026\n' +
    'cardinal;lv prg;zero 0,10~20,30,40,50,60,100,1000\u2026/0.0,10.0,11.0,12.0,13.0,14.0,15.0,16.0\u2026 n%10=0|n%100=11..19|v=2&f%100=11..19;one 1,21,31,41,51,61,71,81\u2026/0.1,1.0,1.1,2.1,3.1,4.1,5.1,6.1\u2026 n%10=1&n%100!=11|v=2&f%10=1&f%100!=11|v!=2&f%10=1;other 2~9,22~29,102,1002\u2026/0.2~0.9,1.2~1.9,10.2,100.2,1000.2\u2026\n' +
    'cardinal;mk;one 1,21,31,41,51,61,71,81\u2026/0.1,1.1,2.1,3.1,4.1,5.1,6.1,7.1\u2026 v=0&i%10=1&i%100!=11|f%10=1&f%100!=11;other 0,2~16,100,1000,10000,100000,1000000\u2026/0.0,0.2~1.0,1.2~1.7,10.0,100.0,1000.0,10000.0,100000.0\u2026\n' +
    'cardinal;mo ro;one 1/ i=1&v=0;few 0,2~16,101,1001\u2026/0.0~1.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026 v!=0|n=0|n!=1&n%100=1..19;other 20~35,100,1000,10000,100000,1000000\u2026/\n' +
    'cardinal;mt;one 1/1.0,1.00,1.000,1.0000 n=1;two 2/2.0,2.00,2.000,2.0000 n=2;few 0,3~10,103~109,1003\u2026/0.0,3.0,4.0,5.0,6.0,7.0,8.0,9.0\u2026 n=0|n%100=3..10;many 11~19,111~117,1011\u2026/11.0,12.0,13.0,14.0,15.0,16.0,17.0,18.0\u2026 n%100=11..19;other 20~35,100,1000,10000,100000,1000000\u2026/0.1~0.9,1.1~1.7,10.1,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;pl;one 1/ i=1&v=0;few 2~4,22~24,32~34,42~44,52~54,62,102,1002\u2026/ v=0&i%10=2..4&i%100!=12..14;many 0,5~19,100,1000,10000,100000,1000000\u2026/ v=0&i!=1&i%10=0..1|v=0&i%10=5..9|v=0&i%100=12..14;other /0.0~1.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;ru uk;one 1,21,31,41,51,61,71,81\u2026/ v=0&i%10=1&i%100!=11;few 2~4,22~24,32~34,42~44,52~54,62,102,1002\u2026/ v=0&i%10=2..4&i%100!=12..14;many 0,5~19,100,1000,10000,100000,1000000\u2026/ v=0&i%10=0|v=0&i%10=5..9|v=0&i%100=11..14;other /0.0~1.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;sgs;one 1,21,31,41,51,61,71,81\u2026/1.0,21.0,31.0,41.0,51.0,61.0,71.0,81.0\u2026 n%10=1&n%100!=11;two 2/2.0,2.00,2.000,2.0000 n=2;few 3~9,22~29,32,102,1002\u2026/3.0,4.0,5.0,6.0,7.0,8.0,9.0,22.0\u2026 n!=2&n%10=2..9&n%100!=11..19;many /0.1~0.9,1.1~1.7,10.1,100.1,1000.1\u2026 f!=0;other 0,10~20,30,40,50,60,100,1000\u2026/0.0,10.0,11.0,12.0,13.0,14.0,15.0,16.0\u2026\n' +
    'cardinal;shi;one 0,1/0.0~1.0,0.00~0.04 i=0|n=1;few 2~10/2.0,3.0,4.0,5.0,6.0,7.0,8.0,9.0\u2026 n=2..10;other 11~26,100,1000,10000,100000,1000000\u2026/1.1~1.9,2.1~2.7,10.1,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;si;one 0,1/0.0,0.1,1.0,0.00,0.01,1.00,0.000,0.001\u2026 n=0,1|i=0&f=1;other 2~17,100,1000,10000,100000,1000000\u2026/0.2~0.9,1.1~1.8,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'cardinal;sl;one 1,101,201,301,401,501,601,701\u2026/ v=0&i%100=1;two 2,102,202,302,402,502,602,702\u2026/ v=0&i%100=2;few 3,4,103,104,203,204,303,304\u2026/0.0~1.5,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026 v=0&i%100=3..4|v!=0;other 0,5~19,100,1000,10000,100000,1000000\u2026/\n' +
    'cardinal;tzm;one 0,1,11~24/0.0,1.0,11.0,12.0,13.0,14.0,15.0,16.0\u2026 n=0..1|n=11..99;other 2~10,100~106,1000,10000,100000,1000000\u2026/0.1~0.9,1.1~1.7,10.0,100.0,1000.0,10000.0,100000.0,1000000.0\u2026\n' +
    'ordinal;af;few 2~17,102,1002\u2026/ i%100=2..19;other 0,1,20~33,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;und;other 0~15,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;as bn;one 1,5,7~10/ n=1,5,7,8,9,10;two 2,3/ n=2,3;few 4/ n=4;many 6/ n=6;other 0,11~25,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;az;one 1,2,5,7,8,11,12,15\u2026/ i%10=1,2,5,7,8|i%100=20,50,70,80;few 3,4,13,14,23,24,33,34\u2026/ i%10=3,4|i%1000=100,200,300,400,500,600,700,800,900;many 0,6,16,26,36,40,46,56\u2026/ i=0|i%10=6|i%100=40,60,90;other 9,10,19,29,30,39,49,59\u2026/\n' +
    'ordinal;bal fil fr ga hy lo mo ms ro tl vi;one 1/ n=1;other 0,2~16,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;be;few 2,3,22,23,32,33,42,43\u2026/ n%10=2,3&n%100!=12,13;other 0,1,4~17,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;bg;one 1,21,31,41,51,61,71,81\u2026/ i%10=1&i%100!=11;two 2,22,32,42,52,62,72,82\u2026/ i%10=2&i%100!=12;few 3,4,23,24,33,34,43,44\u2026/ i%10=3,4&i%100!=13,14;other 0,5~19,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;blo;zero 0/ i=0;one 1/ i=1;few 2~6/ i=2,3,4,5,6;other 7~22,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;ca;one 1,3/ n=1,3;two 2/ n=2;few 4/ n=4;other 0,5~19,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;cy;zero 0,7~9/ n=0,7,8,9;one 1/ n=1;two 2/ n=2;few 3,4/ n=3,4;many 5,6/ n=5,6;other 10~25,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;en;one 1,21,31,41,51,61,71,81\u2026/ n%10=1&n%100!=11;two 2,22,32,42,52,62,72,82\u2026/ n%10=2&n%100!=12;few 3,23,33,43,53,63,73,83\u2026/ n%10=3&n%100!=13;other 0,4~18,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;es;one 1,3,13,21,23,31,33,41\u2026/ n%10=1,3&n%100!=11;other 0,2,4~12,14~18,100,1000,10000,100000\u2026/\n' +
    'ordinal;gd;one 1,11/ n=1,11;two 2,12/ n=2,12;few 3,13/ n=3,13;other 0,4~10,14~21,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;gu hi;one 1/ n=1;two 2,3/ n=2,3;few 4/ n=4;many 6/ n=6;other 0,5,7~20,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;hu;one 1,5/ n=1,5;other 0,2~4,6~17,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;it lld sc vec;many 8,11,80,800/ n=11,8,80,800;other 0~7,9,10,12~17,100,1000,10000,100000\u2026/\n' +
    'ordinal;ka;one 1/ i=1;many 0,2~16,102,1002\u2026/ i=0|i%100=2..20,40,60,80;other 21~36,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;kk;many 6,9,10,16,19,20,26,29\u2026/ n%10=6|n%10=9|n%10=0&n!=0;other 0~5,7,8,11~15,17,18,21,101\u2026/\n' +
    'ordinal;kok mr;one 1/ n=1;two 2,3/ n=2,3;few 4/ n=4;other 0,5~19,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;kw;one 1~4,21~24,41~44,61~64,101,1001\u2026/ n=1..4|n%100=1..4,21..24,41..44,61..64,81..84;many 5,105,205,305,405,505,605,705\u2026/ n=5|n%100=5;other 0,6~20,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;lij scn;many 8,11,80~89,800~803/ n=11,8,80..89,800..899;other 0~7,9,10,12~17,100,1000,10000,100000\u2026/\n' +
    'ordinal;mk;one 1,21,31,41,51,61,71,81\u2026/ i%10=1&i%100!=11;two 2,22,32,42,52,62,72,82\u2026/ i%10=2&i%100!=12;many 7,8,27,28,37,38,47,48\u2026/ i%10=7,8&i%100!=17,18;other 0,3~6,9~19,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;ne;one 1~4/ n=1..4;other 0,5~19,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;or;one 1,5,7~9/ n=1,5,7..9;two 2,3/ n=2,3;few 4/ n=4;many 6/ n=6;other 0,10~24,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;sq;one 1/ n=1;many 4,24,34,44,54,64,74,84\u2026/ n%10=4&n%100!=14;other 0,2,3,5~17,100,1000,10000,100000\u2026/\n' +
    'ordinal;sv;one 1,2,21,22,31,32,41,42\u2026/ n%10=1,2&n%100!=11,12;other 0,3~17,100,1000,10000,100000,1000000\u2026/\n' +
    'ordinal;tk;few 6,9,10,16,19,26,29,36\u2026/ n%10=6,9|n=10;other 0~5,7,8,11~15,17,18,20,100\u2026/\n' +
    'ordinal;uk;few 3,23,33,43,53,63,73,83\u2026/ n%10=3&n%100!=13;other 0~2,4~16,100,1000,10000,100000,1000000\u2026/\n' +
    'percent;ar;0\u200e%\u200e\n' +
    'percent;ar-bh ar-dj ar-eg ar-er ar-il ar-iq ar-jo ar-km ar-kw ar-lb ar-mr ar-om ar-ps ar-qa ar-sa ar-sd ar-so ar-ss ar-sy ar-td ar-ye sd;0\u066a\u061c\n' +
    'percent;bas be br bua ca ce cs cv da de dsb dua dz en-at en-de en-dk en-fi en-no en-se es fi fo fr gl gsw hr hsb kl ksh lb lt mk nb nds nn no qu rn ro ru se sk sl smn sv tk tt zgh;0\u00a0%\n' +
    'percent;blo eu;%\u00a00\n' +
    'percent;ckb;0\u00a0\u066a\n' +
    'percent;de-ch de-li es-ar es-bo es-br es-bz es-cl es-co es-cr es-cu es-do es-ec es-gt es-hn es-mx es-ni es-pa es-pe es-pr es-py es-sv es-us es-uy es-ve fr-ch;0%\n' +
    'percent;fa ks lrc mzn ps ur;0\u066a\n' +
    'percent;ku tr;%0\n' +
    'percent;oc;0\u202f%\n' +
    'digits;adlm;\ud83a\udd50\ud83a\udd51\ud83a\udd52\ud83a\udd53\ud83a\udd54\ud83a\udd55\ud83a\udd56\ud83a\udd57\ud83a\udd58\ud83a\udd59\n' +
    'digits;arab;\u0660\u0661\u0662\u0663\u0664\u0665\u0666\u0667\u0668\u0669\n' +
    'digits;arabext;\u06f0\u06f1\u06f2\u06f3\u06f4\u06f5\u06f6\u06f7\u06f8\u06f9\n' +
    'digits;beng;\u09e6\u09e7\u09e8\u09e9\u09ea\u09eb\u09ec\u09ed\u09ee\u09ef\n' +
    'digits;cakm;\ud804\udd36\ud804\udd37\ud804\udd38\ud804\udd39\ud804\udd3a\ud804\udd3b\ud804\udd3c\ud804\udd3d\ud804\udd3e\ud804\udd3f\n' +
    'digits;deva;\u0966\u0967\u0968\u0969\u096a\u096b\u096c\u096d\u096e\u096f\n' +
    'digits;gujr;\u0ae6\u0ae7\u0ae8\u0ae9\u0aea\u0aeb\u0aec\u0aed\u0aee\u0aef\n' +
    'digits;guru;\u0a66\u0a67\u0a68\u0a69\u0a6a\u0a6b\u0a6c\u0a6d\u0a6e\u0a6f\n' +
    'digits;hanidec;\u3007\u4e00\u4e8c\u4e09\u56db\u4e94\u516d\u4e03\u516b\u4e5d\n' +
    'digits;khmr;\u17e0\u17e1\u17e2\u17e3\u17e4\u17e5\u17e6\u17e7\u17e8\u17e9\n' +
    'digits;knda;\u0ce6\u0ce7\u0ce8\u0ce9\u0cea\u0ceb\u0cec\u0ced\u0cee\u0cef\n' +
    'digits;laoo;\u0ed0\u0ed1\u0ed2\u0ed3\u0ed4\u0ed5\u0ed6\u0ed7\u0ed8\u0ed9\n' +
    'digits;latn;0123456789\n' +
    'digits;mlym;\u0d66\u0d67\u0d68\u0d69\u0d6a\u0d6b\u0d6c\u0d6d\u0d6e\u0d6f\n' +
    'digits;mymr;\u1040\u1041\u1042\u1043\u1044\u1045\u1046\u1047\u1048\u1049\n' +
    'digits;nkoo;\u07c0\u07c1\u07c2\u07c3\u07c4\u07c5\u07c6\u07c7\u07c8\u07c9\n' +
    'digits;olck;\u1c50\u1c51\u1c52\u1c53\u1c54\u1c55\u1c56\u1c57\u1c58\u1c59\n' +
    'digits;orya;\u0b66\u0b67\u0b68\u0b69\u0b6a\u0b6b\u0b6c\u0b6d\u0b6e\u0b6f\n' +
    'digits;tamldec;\u0be6\u0be7\u0be8\u0be9\u0bea\u0beb\u0bec\u0bed\u0bee\u0bef\n' +
    'digits;telu;\u0c66\u0c67\u0c68\u0c69\u0c6a\u0c6b\u0c6c\u0c6d\u0c6e\u0c6f\n' +
    'digits;thai;\u0e50\u0e51\u0e52\u0e53\u0e54\u0e55\u0e56\u0e57\u0e58\u0e59\n' +
    'digits;tibt;\u0f20\u0f21\u0f22\u0f23\u0f24\u0f25\u0f26\u0f27\u0f28\u0f29\n' +
    'digits;vaii;\ua620\ua621\ua622\ua623\ua624\ua625\ua626\ua627\ua628\ua629\n' +
    'number;ady af ba br bua cs cv de-at en-cz en-ee en-fi en-hu en-lt en-lv en-no en-pt en-se en-sk en-ua en-za es-cr fr-ca gl kbd kea kk kk-cyrl-af kk-cyrl-cn kk-cyrl-ir kk-cyrl-mn ky ky-cyrl-cn ky-cyrl-tr oc prg pt-ao ru sah sk szl tg tg-cyrl-pk tk tt uk uz uz-cyrl-af uz-latn-af;latn;,;\u00a0;3,3,1;-;;+;\n' +
    'number;ar he ur;latn;.;,;3,3,1;\u200e-;;\u200e+;\n' +
    'number;ar-bh ar-dj ar-eg ar-er ar-il ar-iq ar-jo ar-km ar-kw ar-lb ar-mr ar-om ar-ps ar-qa ar-sa ar-sd ar-so ar-ss ar-sy ar-td ar-ye;arab;\u066b;\u066c;3,3,1;\u061c-;;\u061c+;\n' +
    'number;ar-dz ar-ly ar-ma ar-tn;latn;,;.;3,3,1;\u200e-;;\u200e+;\n' +
    'number;as bn;beng;.;,;3,2,1;-;;+;\n' +
    'number;ast az az-latn-iq az-latn-ir az-latn-ru bs ca da de dsb el en-at en-be en-de en-dk en-es en-id en-it en-nl en-pl en-ro en-si es-ar es-bo es-cl es-co es-ec es-py es-uy es-ve fr-lu fr-ma fy hsb id is jv kgp ku ku-latn-am ku-latn-az ku-latn-ge ku-latn-iq ku-latn-ir ku-latn-lb ku-latn-tm lb lij lld lo mk ms-bn ms-id nds nl pms pt qu-bo ro rw sc scn sr su sw-cd tr vi vmw wo yrl;latn;,;.;3,3,1;-;;+;\n' +
    'number;az-arab az-cyrl az-iq az-ir az-ru es-419 es-br es-bz es-cu es-do es-gt es-hn es-jp es-mx es-ni es-pa es-pe es-pr es-sv es-us fr-rw ku-am ku-arab ku-az ku-cyrl ku-ge ku-iq ku-ir ku-lb ku-tm ky-arab ky-cn ky-latn ky-tr ms-arab-bn ms-arab-id pa-arab pa-pk sd-deva sd-in ta-my ta-sg tg-arab tg-pk und uz-af uz-arab;latn;.;,;3,3,1;-;;+;\n' +
    'number;be bg hu hy ie ka lv pl pt-ch pt-cv pt-fr pt-gq pt-gw pt-lu pt-mo pt-mz pt-pt pt-st pt-tl ru-ua sq;latn;,;\u00a0;3,3,2;-;;+;\n' +
    'number;bgc bho raj;deva;.;,;3,3,1;-;;+;\n' +
    'number;blo en-fr en-ge eo fr rm vec;latn;,;\u202f;3,3,1;-;;+;\n' +
    'number;bn-in brx en-in gu hi kok kxv ml or pa pa-guru-pk ta te xnr;latn;.;,;3,2,1;-;;+;\n' +
    'number;ckb;arab;\u066b;\u066c;3,3,1;\u200f-;;\u200f+;\n' +
    "number;de-ch de-li en-ch;latn;.;';3,3,1;-;;+;\n" +
    'number;ee;latn;.;,;3,3,3;-;;+;\n' +
    'number;es ia it;latn;,;.;3,3,2;-;;+;\n' +
    'number;et;latn;,;\u00a0;3,3,2;\u2212;;+;\n' +
    'number;eu fo hr;latn;,;.;3,3,1;\u2212;;+;\n' +
    'number;fa;arabext;\u066b;\u066c;3,3,1;\u200e\u2212;;\u200e+;\n' +
    'number;ff-adlm;adlm;.;\u2e41;3,3,1;-;;+;\n' +
    'number;fi ksh lt nb nn no sv;latn;,;\u00a0;3,3,1;\u2212;;+;\n' +
    "number;fr-ch lmo;latn;,;';3,3,1;-;;+;\n" +
    "number;it-ch;latn;.;';3,3,2;-;;+;\n" +
    'number;kk-af kk-arab kk-cn kk-ir kk-mn to tyv xh;latn;.;\u00a0;3,3,1;-;;+;\n' +
    'number;ks ps ur-in;arabext;\u066b;\u066c;3,3,1;\u200e-\u200e;;\u200e+\u200e;\n' +
    'number;mni;beng;.;,;3,3,1;-;;+;\n' +
    'number;mr ne sa;deva;.;,;3,2,1;-;;+;\n' +
    'number;my;mymr;.;,;3,3,1;-;;+;\n' +
    'number;nqo;nkoo;.;\u060c;3,3,1;-;;+;\n' +
    'number;sat;olck;.;,;3,3,1;-;;+;\n' +
    'number;sd sd-arab-in;arab;.;\u066c;3,3,1;\u061c-;;\u061c+;\n' +
    'number;sl;latn;,;.;3,3,2;\u2212;;+;\n' +
    'number;ar-u-nu-arab;arab;\u066b;\u066c;3,3,1;\u061c-;;\u061c+;\n' +
    'number;ug-arab-kz-u-nu-arabext ug-arab-mn-u-nu-arabext ug-u-nu-arabext ur-u-nu-arabext;arabext;\u066b;\u066c;3,3,1;\u200e-\u200e;;\u200e+\u200e;\n' +
    'number;ug-cyrl-u-nu-arabext ug-kz-u-nu-arabext ug-mn-u-nu-arabext\n' +
    'number;bn-in-u-nu-beng;beng;.;,;3,2,1;-;;+;\n' +
    'number;brx-u-nu-deva hi-u-nu-deva kok-u-nu-deva kxv-deva-u-nu-deva xnr-u-nu-deva;deva;.;,;3,2,1;-;;+;\n' +
    'number;doi-u-nu-deva mai-u-nu-deva;deva;.;,;3,3,1;-;;+;\n' +
    'number;hi-latn-u-nu-deva\n' +
    'number;gu-u-nu-gujr;gujr;.;,;3,2,1;-;;+;\n' +
    'number;pa-arab-u-nu-guru pa-pk-u-nu-guru\n' +
    'number;pa-guru-pk-u-nu-guru pa-u-nu-guru;guru;.;,;3,2,1;-;;+;\n' +
    'number;yue-u-nu-hanidec zh-u-nu-hanidec;hanidec;.;,;3,3,1;-;;+;\n' +
    'number;km-u-nu-khmr;khmr;,;.;3,3,1;-;;+;\n' +
    'number;kn-u-nu-knda;knda;.;,;3,3,1;-;;+;\n' +
    'number;lo-u-nu-laoo;laoo;,;.;3,3,1;-;;+;\n' +
    'number;ar-bh-u-nu-latn ar-dj-u-nu-latn ar-eg-u-nu-latn ar-er-u-nu-latn ar-il-u-nu-latn ar-iq-u-nu-latn ar-jo-u-nu-latn ar-km-u-nu-latn ar-kw-u-nu-latn ar-om-u-nu-latn ar-ps-u-nu-latn ar-qa-u-nu-latn ar-sa-u-nu-latn ar-sd-u-nu-latn ar-so-u-nu-latn ar-ss-u-nu-latn ar-sy-u-nu-latn ar-td-u-nu-latn ar-ye-u-nu-latn ur-in-u-nu-latn;latn;.;,;3,3,1;\u200e-;;\u200e+;\n' +
    'number;ar-lb-u-nu-latn ar-mr-u-nu-latn;latn;,;.;3,3,1;\u200e-;;\u200e+;\n' +
    'number;as-u-nu-latn bn-u-nu-latn mr-u-nu-latn ne-u-nu-latn sa-u-nu-latn;latn;.;,;3,2,1;-;;+;\n' +
    'number;bgc-u-nu-latn bho-u-nu-latn mni-u-nu-latn my-u-nu-latn raj-u-nu-latn sat-u-nu-latn sd-arab-in-u-nu-latn sd-u-nu-latn;latn;.;,;3,3,1;-;;+;\n' +
    'number;ckb-u-nu-latn;latn;.;,;3,3,1;-;;\u200e+;\n' +
    'number;fa-u-nu-latn;latn;.;,;3,3,1;\u200e\u2212;;\u200e+;\n' +
    'number;ff-adlm-u-nu-latn;latn;.;\u2e41;3,3,1;-;;+;\n' +
    'number;ks-u-nu-latn nqo-u-nu-latn;latn;.;\u060c;3,3,1;-;;+;\n' +
    'number;ps-u-nu-latn;latn;,;.;3,3,1;\u200e\u2212;;\u200e+;\n' +
    'number;sd-deva-u-nu-latn sd-in-u-nu-latn\n' +
    'number;ml-u-nu-mlym;mlym;.;,;3,2,1;-;;+;\n' +
    'number;kxv-orya-u-nu-orya or-u-nu-orya;orya;.;,;3,2,1;-;;+;\n' +
    'number;ta-my-u-nu-tamldec ta-sg-u-nu-tamldec;tamldec;.;,;3,3,1;-;;+;\n' +
    'number;ta-u-nu-tamldec;tamldec;.;,;3,2,1;-;;+;\n' +
    'number;kxv-telu-u-nu-telu;telu;.;,;3,2,1;-;;+;\n' +
    'number;te-u-nu-telu;telu;.;,;3,3,1;-;;+;\n' +
    'number;th-u-nu-thai;thai;.;,;3,3,1;-;;+;\n' +
    'and;af fy nl;{0}, {1};{0}, {1};{0} en {1};{0} en {1}\n' +
    'and;ak;{0}, {1};{0}, {1};{0}, ne {1};{0} ne {1}\n' +
    'and;am;{0}\u1363 {1};{0}\u1363 {1};{0} \u12a5\u1293 {1};{0} \u12a5\u1293 {1}\n' +
    'and;ar;{0} \u0648{1};{0} \u0648{1};{0} \u0648{1};{0} \u0648{1}\n' +
    'and;as;{0}, {1};{0}, {1};{0} \u0986\u09f0\u09c1 {1};{0} \u0986\u09f0\u09c1 {1}\n' +
    'and;ast lld;{0}, {1};{0}, {1};{0} y {1};{0} y {1}\n' +
    'and;az az-latn-iq az-latn-ir az-latn-ru;{0}, {1};{0}, {1};{0} v\u0259 {1};{0} v\u0259 {1}\n' +
    'and;az-arab az-cyrl az-iq az-ir az-ru ha-arab ha-cm ha-sd ku-am ku-arab ku-az ku-cyrl ku-ge ku-iq ku-ir ku-lb ku-tm ky-arab ky-cn ky-latn ky-tr ms-arab ms-cc pa-arab pa-pk sd-deva sd-in tg-arab tg-pk ug-cyrl ug-kz ug-mn und uz-af uz-arab uz-cn uz-cyrl;{0}, {1};{0}, {1};{0}, {1};{0}, {1}\n' +
    'and;ba tt;{0}, {1};{0}, {1};{0} \u04bb\u04d9\u043c {1};{0} \u04bb\u04d9\u043c {1}\n' +
    'and;be uk;{0}, {1};{0}, {1};{0} \u0456 {1};{0} \u0456 {1}\n' +
    'and;bg bs-cyrl mk ru sr sr-cyrl-me sr-cyrl-ro sr-cyrl-tr;{0}, {1};{0}, {1};{0} \u0438 {1};{0} \u0438 {1}\n' +
    'and;blo sw;{0}, {1};{0}, {1};{0} na {1};{0} na {1}\n' +
    'and;bn;{0}, {1};{0}, {1};{0} \u098f\u09ac\u0982 {1};{0} \u098f\u09ac\u0982 {1}\n' +
    'and;br;{0}, {1};{0}, {1};{0} ha {1};{0} ha {1}\n' +
    'and;brx;{0}, {1};{0}, {1};{0}, \u0906\u0930\u094b {1};{0} \u0906\u0930\u094b {1}\n' +
    'and;bs ca hr kea pl sr-latn sr-me sr-ro sr-tr;{0}, {1};{0}, {1};{0} i {1};{0} i {1}\n' +
    'and;ceb;{0}, {1};{0}, {1};{0}, ug {1};{0} ug {1}\n' +
    'and;chr;{0}, {1};{0}, {1};{0}, \u13a0\u13b4 {1};{0} \u13a0\u13b4 {1}\n' +
    'and;cs;{0}, {1};{0}, {1};{0} a\u00a0{1};{0} a\u00a0{1}\n' +
    'and;csw;{0}, {1};{0}, {1};{0}, {1};{0} \u140a\u1420\u1418 {1}\n' +
    'and;cv;{0}, {1};{0}, {1};{0} \u0442\u0430\u0442\u0430 {1};{0} \u0442\u0430\u0442\u0430 {1}\n' +
    'and;cy;{0}, {1};{0}, {1};{0}, a(c) {1};{0} a(c) {1}\n' +
    'and;da is nb nn no;{0}, {1};{0}, {1};{0} og {1};{0} og {1}\n' +
    'and;de;{0}, {1};{0}, {1};{0} und {1};{0} und {1}\n' +
    'and;doi;{0}, {1};{0}, {1};{0}, \u0924\u0947 {1};{0} \u0924\u0947 {1}\n' +
    'and;dsb hsb;{0}, {1};{0}, {1};{0} a {1};{0} a {1}\n' +
    'and;ee;{0}, {1};{0}, {1};{0}, kple {1};{0} kple {1}\n' +
    'and;el;{0}, {1};{0}, {1};{0} \u03ba\u03b1\u03b9 {1};{0} \u03ba\u03b1\u03b9 {1}\n' +
    'and;en ug ug-arab-kz ug-arab-mn;{0}, {1};{0}, {1};{0}, and {1};{0} and {1}\n' +
    'and;en-001 en-150 en-ag en-ai en-at en-au en-bb en-be en-bm en-bs en-bw en-bz en-ca en-cc en-ch en-ck en-cm en-cx en-cy en-cz en-de en-dg en-dk en-dm en-ee en-er en-es en-fi en-fj en-fk en-fm en-fr en-gb en-gd en-ge en-gg en-gh en-gi en-gm en-gs en-gy en-hk en-hu en-id en-ie en-il en-im en-in en-io en-it en-je en-jm en-ke en-ki en-kn en-ky en-lc en-lr en-ls en-lt en-lv en-mg en-mo en-ms en-mt en-mu en-mv en-mw en-my en-na en-nf en-ng en-nl en-no en-nr en-nu en-nz en-pg en-pk en-pl en-pn en-pt en-pw en-ro en-rw en-sb en-sc en-sd en-se en-sg en-sh en-si en-sk en-sl en-ss en-sx en-sz en-tc en-tk en-to en-tt en-tv en-tz en-ua en-ug en-vc en-vg en-vu en-ws en-za en-zm en-zw;{0}, {1};{0}, {1};{0} and {1};{0} and {1}\n' +
    'and;eo;{0}, {1};{0}, {1};{0} kaj {1};{0} kaj {1}\n' +
    'and;es;{0}, {1};{0}, {1};{0} y {1}|i|{0} e {1};{0} y {1}|i|{0} e {1}\n' +
    'and;et fi;{0}, {1};{0}, {1};{0} ja {1};{0} ja {1}\n' +
    'and;eu;{0}, {1};{0}, {1};{0} eta {1};{0} eta {1}\n' +
    'and;fa;{0}\u060c\u200f {1};{0}\u060c\u200f {1};{0}\u060c \u0648 {1};{0} \u0648 {1}\n' +
    'and;ff-adlm;{0}\u2e41 {1};{0}\u2e41 {1};{0}\u2e41 \ud83a\udd2b {1};{0} \ud83a\udd2b {1}\n' +
    'and;fil;{0}, {1};{0}, {1};{0}, at {1};{0} at {1}\n' +
    'and;fo;{0}, {1};{0}, {1};{0}, og {1};{0} og {1}\n' +
    'and;fr;{0}, {1};{0}, {1};{0} et {1};{0} et {1}\n' +
    'and;ga gd;{0}, {1};{0}, {1};{0} agus {1};{0} agus {1}\n' +
    'and;gl ia it pt rm sc scn vec;{0}, {1};{0}, {1};{0} e {1};{0} e {1}\n' +
    'and;gu;{0}, {1};{0}, {1};{0} \u0a85\u0aa8\u0ac7 {1};{0} \u0a85\u0aa8\u0ac7 {1}\n' +
    'and;ha ha-latn-cm ha-latn-sd;{0}, {1};{0}, {1};{0}, da {1};{0} da {1}\n' +
    'and;he;{0}, {1};{0}, {1};{0} \u05d5{1}|not-hebrew|{0} \u05d5\u2011{1};{0} \u05d5{1}|not-hebrew|{0} \u05d5\u2011{1}\n' +
    'and;hi-latn;{0}, {1};{0}, {1};{0}, aur {1};{0} aur {1}\n' +
    'and;hi;{0}, {1};{0}, {1};{0} \u0914\u0930 {1};{0} \u0914\u0930 {1}\n' +
    'and;hu;{0}, {1};{0}, {1};{0} \u00e9s {1};{0} \u00e9s {1}\n' +
    'and;hy;{0}, {1};{0}, {1};{0} \u0587 {1};{0} \u0587 {1}\n' +
    'and;id;{0}, {1};{0}, {1};{0}, dan {1};{0} dan {1}\n' +
    'and;ie;{0}, {1};{0}, {1};{0}, {1};{0} e {1}\n' +
    'and;ig;{0}, {1};{0}, {1};{0}, na {1};{0} na {1}\n' +
    'and;ii;{0}\u3001{1};{0}\u3001{1};{0}\ua30b\ua180{1};{0}\ua30b\ua180{1}\n' +
    'and;ja;{0}\u3001{1};{0}\u3001{1};{0}\u3001{1};{0}\u3001{1}\n' +
    'and;jv;{0}, {1};{0}, {1};{0}, lan {1};{0} lan {1}\n' +
    'and;ka;{0}, {1};{0}, {1};{0} \u10d3\u10d0 {1};{0} \u10d3\u10d0 {1}\n' +
    'and;kek;{0}, {1};{0}, {1};{0}, ut {1};{0} ut {1}\n' +
    'and;kgp;{0}, {1};{0}, {1};{0} kar {1};{0} kar {1}\n' +
    'and;kk kk-cyrl-af kk-cyrl-cn kk-cyrl-ir kk-cyrl-mn;{0}, {1};{0}, {1};{0}, {1};{0} \u0436\u04d9\u043d\u0435 {1}\n' +
    'and;kk-af kk-arab kk-cn kk-ir kk-mn;{0}\u060c {1};{0}\u060c {1};{0} \u062c\u0627\u0646\u06d5 {1};{0} \u062c\u0627\u0646\u06d5 {1}\n' +
    'and;km;{0}, {1};{0}, {1};{0} \u1793\u17b7\u1784 {1};{0} \u1793\u17b7\u1784\u200b{1}\n' +
    'and;kn;{0}, {1};{0}, {1};{0}, \u0cae\u0ca4\u0ccd\u0ca4\u0cc1 {1};{0} \u0cae\u0ca4\u0ccd\u0ca4\u0cc1 {1}\n' +
    'and;ko;{0}, {1};{0}, {1};{0} \ubc0f {1};{0} \ubc0f {1}\n' +
    'and;kok-latn;{0}, {1};{0}, {1};{0}, ani {1};{0} ani {1}\n' +
    'and;ks-deva;{0}, {1};{0}, {1};{0}, \u0924\u093f {1};{0} \u0924\u093f {1}\n' +
    'and;ks;{0}\u060c {1};{0}\u060c {1};{0}\u060c \u062a\u0655\u06c1 {1};{0} \u062a\u0655\u06c1 {1}\n' +
    'and;ksh lv;{0}, {1};{0}, {1};{0} un {1};{0} un {1}\n' +
    'and;ku ku-latn-am ku-latn-az ku-latn-ge ku-latn-iq ku-latn-ir ku-latn-lb ku-latn-tm;{0}, {1};{0}, {1};{0} \u00fb {1};{0} \u00fb {1}\n' +
    'and;kxv-deva;{0}, {1};{0}, {1};{0}, \u0911\u0921\u093c\u0947 {1};{0} \u0911\u0921\u093c\u0947 {1}\n' +
    'and;kxv-orya;{0}, {1};{0}, {1};{0}, \u0b05\u0b21\u0b3c\u0b47 {1};{0} \u0b05\u0b21\u0b3c\u0b47 {1}\n' +
    'and;kxv-telu;{0}, {1};{0}, {1};{0}, \u0c2e\u0c30\u0c3f\u0c2f\u0c41 {1};{0} \u0c2e\u0c30\u0c3f\u0c2f\u0c41 {1}\n' +
    'and;kxv;{0}, {1};{0}, {1};{0}, a\u1e0de {1};{0} a\u1e0de {1}\n' +
    'and;ky ky-cyrl-cn ky-cyrl-tr;{0}, {1};{0}, {1};{0} \u0436\u0430\u043d\u0430 {1};{0} \u0436\u0430\u043d\u0430 {1}\n' +
    'and;lb;{0}, {1};{0}, {1};{0} a(n) {1};{0} a(n) {1}\n' +
    'and;lo;{0}, {1};{0}, {1};{0}, {1};{0} \u0ec1\u0ea5\u0eb0 {1}\n' +
    'and;lt;{0}, {1};{0}, {1};{0} ir {1};{0} ir {1}\n' +
    'and;mai;{0}, {1};{0}, {1};{0}, \u0914\u0930 {1};{0} \u0914\u0930 {1}\n' +
    'and;mni;{0}, {1};{0}, {1};{0} \u0985\u09ae\u09b8\u09c1\u0982 {1};{0} \u0985\u09ae\u09b8\u09c1\u0982 {1}\n' +
    'and;mr;{0}, {1};{0}, {1};{0} \u0906\u0923\u093f {1};{0} \u0906\u0923\u093f {1}\n' +
    'and;ms ms-latn-cc;{0}, {1};{0}, {1};{0} dan {1};{0} dan {1}\n' +
    'and;mt;{0}, {1};{0}, {1};{0}, u {1};{0} u {1}\n' +
    'and;my;{0}\u104a {1};{0}\u104a {1};{0} \u1014\u103e\u1004\u1037\u103a {1};{0} \u1014\u103e\u1004\u1037\u103a {1}\n' +
    'and;ne;{0}, {1};{0}, {1};{0} \u0930 {1};{0} \u0930 {1}\n' +
    'and;or;{0}, {1};{0}, {1};{0}, \u0b13 {1};{0} \u0b13 {1}\n' +
    'and;pa pa-guru-pk;{0}, {1};{0}, {1};{0} \u0a05\u0a24\u0a47 {1};{0} \u0a05\u0a24\u0a47 {1}\n' +
    'and;pcm;{0}, {1};{0}, {1};{0}, an {1};{0} an {1}\n' +
    'and;ps;{0}\u060c {1};{0}\u060c {1};{0}\u060c \u0627\u0648 {1};{0} \u0627\u0648 {1}\n' +
    'and;ro;{0}, {1};{0}, {1};{0} \u0219i {1};{0} \u0219i {1}\n' +
    'and;sa;{0}, {1};{0}, {1};{0}, \u0924\u0925\u093e {1};{0} \u0924\u0925\u093e {1}\n' +
    'and;sah;{0}, {1};{0}, {1};{0} \u0443\u043e\u043d\u043d\u0430 {1};{0} \u0443\u043e\u043d\u043d\u0430 {1}\n' +
    'and;sd sd-arab-in;{0}\u060c {1};{0}\u060c {1};{0}\u060c \u06fd {1};{0} \u06fd {1}\n' +
    'and;shn;{0}\u104a {1};{0}\u104a {1};{0} \u101c\u1084\u1088 {1};{0} \u101c\u1084\u1088 {1}\n' +
    'and;si;{0}, {1};{0}, {1};{0}, \u0dc3\u0dc4 {1};{0} \u0dc3\u0dc4 {1}\n' +
    'and;sk;{0}, {1};{0}, {1};{0} a {1};{0} a\u00a0{1}\n' +
    'and;sl;{0}, {1};{0}, {1};{0} in {1};{0} in {1}\n' +
    'and;so;{0}, {1};{0}, {1};{0} iyo {1};{0} iyo {1}\n' +
    'and;sq;{0}, {1};{0}, {1};{0} dhe {1};{0} dhe {1}\n' +
    'and;su;{0}, {1};{0}, {1};{0}, sareng {1};{0} sareng {1}\n' +
    'and;sv;{0}, {1};{0}, {1};{0} och {1};{0} och {1}\n' +
    'and;syr;{0} \u0718{1};{0} \u0718{1};{0} \u0718{1};{0} \u0718{1}\n' +
    'and;ta;{0}, {1};{0}, {1};{0} \u0bae\u0bb1\u0bcd\u0bb1\u0bc1\u0bae\u0bcd {1};{0} \u0bae\u0bb1\u0bcd\u0bb1\u0bc1\u0bae\u0bcd {1}\n' +
    'and;te;{0}, {1};{0}, {1};{0} \u0c2e\u0c30\u0c3f\u0c2f\u0c41 {1};{0} \u0c2e\u0c30\u0c3f\u0c2f\u0c41 {1}\n' +
    'and;tg tg-cyrl-pk;{0}, {1};{0}, {1};{0}, {1};{0} \u0432\u0430 {1}\n' +
    'and;th;{0} {1};{0} {1};{0} \u0e41\u0e25\u0e30{1};{0}\u0e41\u0e25\u0e30{1}\n' +
    'and;ti;{0}\u1363 {1};{0}\u1363 {1};{0}\u1295 {1}\u1295;{0}\u1295 {1}\u1295\n' +
    'and;tk;{0}, {1};{0}, {1};{0} we {1};{0} we {1}\n' +
    'and;to;{0} mo {1};{0} mo {1};{0} mo {1};{0} mo {1}\n' +
    'and;tr;{0}, {1};{0}, {1};{0} ve {1};{0} ve {1}\n' +
    'and;ur;{0}\u060c {1};{0}\u060c {1};{0}\u060c \u0627\u0648\u0631 {1};{0} \u0627\u0648\u0631 {1}\n' +
    'and;uz uz-latn-af uz-latn-cn;{0}, {1};{0}, {1};{0} va {1};{0} va {1}\n' +
    'and;vi;{0}, {1};{0}, {1};{0} v\u00e0 {1};{0} v\u00e0 {1}\n' +
    'and;xnr;{0}, {1};{0}, {1};{0}, \u0915\u0928\u0947 {1};{0} \u0915\u0928\u0947 {1}\n' +
    'and;yo;{0}, {1};{0}, {1};{0}, {1};{0} \u00e0ti{1}\n' +
    'and;yrl;{0}, {1};{0}, {1};{0} asu\u00ed {1};{0} asu\u00ed {1}\n' +
    'and;yue;{0}\u3001{1};{0}\u3001{1};{0}\u540c{1};{0}\u540c{1}\n' +
    'and;zh zh-hans-hk zh-hans-mo;{0}\u3001{1};{0}\u3001{1};{0}\u548c{1};{0}\u548c{1}\n' +
    'and;zh-hk zh-mo;{0}\u3001{1};{0}\u3001{1};{0}\u53ca{1};{0}\u53ca{1}\n' +
    'and;zu;{0}, {1};{0}, {1};{0}, ne-{1};{0} ne-{1}\n' +
    'or;af nl;{0}, {1};{0}, {1};{0} of {1};{0} of {1}\n' +
    'or;ak;{0}, {1};{0}, {1};{0}, anaa {1};{0} anaa {1}\n' +
    'or;am;{0}\u1363 {1};{0}\u1363 {1};{0} \u12c8\u12ed\u121d {1};{0} \u12c8\u12ed\u121d {1}\n' +
    'or;ar;{0} \u0623\u0648 {1};{0} \u0623\u0648 {1};{0} \u0623\u0648 {1};{0} \u0623\u0648 {1}\n' +
    'or;as;{0}, {1};{0}, {1};{0} \u09ac\u09be {1};{0} \u09ac\u09be {1}\n' +
    'or;ast ca ia it kea lld sc scn;{0}, {1};{0}, {1};{0} o {1};{0} o {1}\n' +
    'or;az az-latn-iq az-latn-ir az-latn-ru;{0}, {1};{0}, {1};{0}, yaxud {1};{0} yaxud {1}\n' +
    'or;az-arab az-cyrl az-iq az-ir az-ru ha-arab ha-cm ha-sd ku-am ku-arab ku-az ku-cyrl ku-ge ku-iq ku-ir ku-lb ku-tm ky-arab ky-cn ky-latn ky-tr mn-cn mn-mong ms-arab ms-cc pa-arab pa-pk sd-deva sd-in tg-arab tg-pk und uz-af uz-arab uz-cn uz-cyrl;{0}, {1};{0}, {1};{0}, or {1};{0} or {1}\n' +
    'or;ba;{0}, {1};{0}, {1};{0} \u0439\u04d9\u043a\u0438 {1};{0} \u0439\u04d9\u043a\u0438 {1}\n' +
    'or;be;{0}, {1};{0}, {1};{0} \u0446\u0456 {1};{0} \u0446\u0456 {1}\n' +
    'or;bg mk ru sr sr-cyrl-me sr-cyrl-ro sr-cyrl-tr;{0}, {1};{0}, {1};{0} \u0438\u043b\u0438 {1};{0} \u0438\u043b\u0438 {1}\n' +
    'or;blo;{0}, {1};{0}, {1};{0} koo {1};{0} koo {1}\n' +
    'or;bn;{0}, {1};{0}, {1};{0}, \u09ac\u09be {1};{0} \u09ac\u09be {1}\n' +
    'or;br;{0}, {1};{0}, {1};{0} pe {1};{0} pe {1}\n' +
    'or;bs hr sr-latn sr-me sr-ro sr-tr;{0}, {1};{0}, {1};{0} ili {1};{0} ili {1}\n' +
    'or;ceb fil vec;{0}, {1};{0}, {1};{0}, o {1};{0} o {1}\n' +
    'or;chr;{0}, {1};{0}, {1};{0}, \u13a0\u13b4\u13f1\u13a9 {1};{0} \u13a0\u13b4\u13f1\u13a9 {1}\n' +
    'or;cs;{0}, {1};{0}, {1};{0} nebo {1};{0} nebo {1}\n' +
    'or;csw;{0}, {1};{0}, {1};{0}, \u140a\u140d\u1473 {1};{0} \u140a\u140d\u1473 {1}\n' +
    'or;cv;{0}, {1};{0}, {1};{0} \u0435 {1};{0} \u0435 {1}\n' +
    'or;cy;{0}, {1};{0}, {1};{0} neu {1};{0} neu {1}\n' +
    'or;da nb nn no sv;{0}, {1};{0}, {1};{0} eller {1};{0} eller {1}\n' +
    'or;de;{0}, {1};{0}, {1};{0} oder {1};{0} oder {1}\n' +
    'or;dsb hsb;{0}, {1};{0}, {1};{0} abo {1};{0} abo {1}\n' +
    'or;el;{0}, {1};{0}, {1};{0} \u03ae {1};{0} \u03ae {1}\n' +
    'or;en-001 en-150 en-ag en-ai en-at en-au en-bb en-be en-bm en-bs en-bw en-bz en-ca en-cc en-ch en-ck en-cm en-cx en-cy en-cz en-de en-dg en-dk en-dm en-ee en-er en-es en-fi en-fj en-fk en-fm en-fr en-gb en-gd en-ge en-gg en-gh en-gi en-gm en-gs en-gy en-hk en-hu en-id en-ie en-il en-im en-in en-io en-it en-je en-jm en-ke en-ki en-kn en-ky en-lc en-lr en-ls en-lt en-lv en-mg en-mo en-ms en-mt en-mu en-mv en-mw en-my en-na en-nf en-ng en-nl en-no en-nr en-nu en-nz en-pg en-pk en-pl en-pn en-pt en-pw en-ro en-rw en-sb en-sc en-sd en-se en-sg en-sh en-si en-sk en-sl en-ss en-sx en-sz en-tc en-tk en-to en-tt en-tv en-tz en-ua en-ug en-vc en-vg en-vu en-ws en-za en-zm en-zw;{0}, {1};{0}, {1};{0} or {1};{0} or {1}\n' +
    'or;eo;{0}, {1};{0}, {1};{0} a\u016d {1};{0} a\u016d {1}\n' +
    'or;es;{0}, {1};{0}, {1};{0} o {1}|o|{0} u {1};{0} o {1}|o|{0} u {1}\n' +
    'or;et;{0}, {1};{0}, {1};{0} v\u00f5i {1};{0} v\u00f5i {1}\n' +
    'or;eu;{0}, {1};{0}, {1};{0} edo {1};{0} edo {1}\n' +
    'or;fa;{0}\u060c\u200f {1};{0}\u060c\u200f {1};{0}\u060c \u06cc\u0627 {1};{0} \u06cc\u0627 {1}\n' +
    'or;ff-adlm;{0}\u2e41 {1};{0}\u2e41 {1};{0}\u2e41 \ud83a\udd25\ud83a\udd22\ud83a\udd44\ud83a\udd2f\ud83a\udd35\ud83a\udd32 {1};{0} \ud83a\udd25\ud83a\udd22\ud83a\udd44\ud83a\udd2f\ud83a\udd35\ud83a\udd32 {1}\n' +
    'or;fi;{0}, {1};{0}, {1};{0} tai {1};{0} tai {1}\n' +
    'or;fo;{0}, {1};{0}, {1};{0}, ella {1};{0} ella {1}\n' +
    'or;fr gl pt;{0}, {1};{0}, {1};{0} ou {1};{0} ou {1}\n' +
    'or;ga;{0}, {1};{0}, {1};{0} n\u00f3 {1};{0} n\u00f3 {1}\n' +
    'or;gd;{0}, {1};{0}, {1};{0} no {1};{0} no {1}\n' +
    'or;gu;{0}, {1};{0}, {1};{0}, \u0a85\u0aa5\u0ab5\u0abe {1};{0} \u0a85\u0aa5\u0ab5\u0abe {1}\n' +
    'or;ha ha-latn-cm ha-latn-sd;{0}, {1};{0}, {1};{0} ko {1};{0} ko {1}\n' +
    'or;he;{0}, {1};{0}, {1};{0} \u05d0\u05d5 {1};{0} \u05d0\u05d5 {1}\n' +
    'or;hi xnr;{0}, {1};{0}, {1};{0} \u092f\u093e {1};{0} \u092f\u093e {1}\n' +
    'or;hi-latn;{0}, {1};{0}, {1};{0} yaa {1};{0} yaa {1}\n' +
    'or;hu;{0}, {1};{0}, {1};{0} vagy {1};{0} vagy {1}\n' +
    'or;hy;{0}, {1};{0}, {1};{0} \u056f\u0561\u0574 {1};{0} \u056f\u0561\u0574 {1}\n' +
    'or;id ms ms-latn-cc;{0}, {1};{0}, {1};{0}, atau {1};{0} atau {1}\n' +
    'or;ig;{0}, {1};{0}, {1};{0}, ma \u1ecd b\u1ee5 {1};{0} ma \u1ecd b\u1ee5 {1}\n' +
    'or;ii;{0}\u3001{1};{0}\u3001{1};{0}\ua140{1};{0}\ua140{1}\n' +
    'or;is;{0}, {1};{0}, {1};{0} e\u00f0a {1};{0} e\u00f0a {1}\n' +
    'or;ja;{0}\u3001{1};{0}\u3001{1};{0}\u3001\u307e\u305f\u306f{1};{0}\u307e\u305f\u306f{1}\n' +
    'or;jv;{0}, {1};{0}, {1};{0}, utowo {1};{0} utowo {1}\n' +
    'or;ka;{0}, {1};{0}, {1};{0} \u10d0\u10dc {1};{0} \u10d0\u10dc {1}\n' +
    'or;kek;{0}, {1};{0}, {1};{0}, maraj {1};{0} maraj {1}\n' +
    'or;kgp;{0}, {1};{0}, {1};{0} ket\u0169m\u1ef9r {1};{0} ket\u0169m\u1ef9r {1}\n' +
    'or;kk kk-cyrl-af kk-cyrl-cn kk-cyrl-ir kk-cyrl-mn;{0}, {1};{0}, {1};{0}, \u043d\u0435 \u0431\u043e\u043b\u043c\u0430\u0441\u0430 {1};{0} \u043d\u0435 {1}\n' +
    'or;kk-af kk-arab kk-cn kk-ir kk-mn;{0}\u060c {1};{0}\u060c {1};{0} \u0646\u06d5 {1};{0} \u0646\u06d5 {1}\n' +
    'or;km;{0}, {1};{0}, {1};{0} \u17ac {1};{0} \u17ac {1}\n' +
    'or;kn;{0}, {1};{0}, {1};{0}, \u0c85\u0ca5\u0cb5\u0cbe {1};{0} \u0c85\u0ca5\u0cb5\u0cbe {1}\n' +
    'or;ko;{0}, {1};{0}, {1};{0} \ub610\ub294 {1};{0} \ub610\ub294 {1}\n' +
    'or;kok ne;{0}, {1};{0}, {1};{0}, \u0935\u093e {1};{0} \u0935\u093e {1}\n' +
    'or;kok-latn;{0}, {1};{0}, {1};{0}, vo {1};{0} vo {1}\n' +
    'or;ku ku-latn-am ku-latn-az ku-latn-ge ku-latn-iq ku-latn-ir ku-latn-lb ku-latn-tm;{0}, {1};{0}, {1};{0} an {1};{0} an {1}\n' +
    'or;kxv-deva;{0}, {1};{0}, {1};{0}, \u0906\u0906\u0924\u0947\u0901\u00a0{1};{0} \u0906\u0906\u0924\u0947\u0901\u00a0{1}\n' +
    'or;kxv-orya;{0}, {1};{0}, {1};{0}, \u0b06\u0b06\u0b24\u0b47\u0b01 {1};{0} \u0b06\u0b06\u0b24\u0b47\u0b01 {1}\n' +
    'or;kxv-telu;{0}, {1};{0}, {1};{0}, \u0c32\u0c47\u0c26\u0c3e {1};{0} \u0c32\u0c47\u0c26\u0c3e {1}\n' +
    'or;kxv;{0}, {1};{0}, {1};{0}, aadt\u1ebd {1};{0} aa\u1e0d\u1ebd {1}\n' +
    'or;ky ky-cyrl-cn ky-cyrl-tr;{0}, {1};{0}, {1};{0} \u0436\u0435 {1};{0} \u0436\u0435 {1}\n' +
    'or;lo;{0}, {1};{0}, {1};{0} \u0eab\u0ebc\u0eb7 {1};{0} \u0eab\u0ebc\u0eb7 {1}\n' +
    'or;lt;{0}, {1};{0}, {1};{0} ar {1};{0} ar {1}\n' +
    'or;lv;{0}, {1};{0}, {1};{0} vai {1};{0} vai {1}\n' +
    'or;mi;{0}, {1};{0}, {1};{0}, {1} r\u0101nei;{0}, {1} r\u0101nei\n' +
    'or;ml;{0}, {1};{0}, {1};{0}, \u0d05\u0d32\u0d4d\u0d32\u0d46\u0d19\u0d4d\u0d15\u0d3f\u0d7d {1};{0} \u0d05\u0d32\u0d4d\u0d32\u0d46\u0d19\u0d4d\u0d15\u0d3f\u0d7d {1}\n' +
    'or;mn mn-cyrl-cn;{0}, {1};{0}, {1};{0}, {1} \u0437\u044d\u0440\u0433\u0438\u0439\u043d \u0430\u043b\u044c \u043d\u044d\u0433;{0} \u044d\u0441\u0432\u044d\u043b {1}\n' +
    'or;mr;{0}, {1};{0}, {1};{0}, \u0915\u093f\u0902\u0935\u093e {1};{0} \u0915\u093f\u0902\u0935\u093e {1}\n' +
    'or;my;{0}\u104a {1};{0}\u104a {1};{0} \u101e\u102d\u102f\u1037\u1019\u101f\u102f\u1010\u103a {1};{0} \u101e\u102d\u102f\u1037\u1019\u101f\u102f\u1010\u103a {1}\n' +
    'or;or;{0}, {1};{0}, {1};{0} \u0b15\u0b3f\u0b2e\u0b4d\u0b2c\u0b3e {1};{0} \u0b15\u0b3f\u0b2e\u0b4d\u0b2c\u0b3e {1}\n' +
    'or;pa pa-guru-pk;{0}, {1};{0}, {1};{0} \u0a1c\u0a3e\u0a02 {1};{0} \u0a1c\u0a3e\u0a02 {1}\n' +
    'or;pcm;{0}, {1};{0}, {1};{0} \u1ecd {1};{0} \u1ecd {1}\n' +
    'or;pl;{0}, {1};{0}, {1};{0} lub {1};{0} lub {1}\n' +
    'or;ps;{0}, {1};{0}, {1};{0}, \u06cc\u0627 {1};{0} or {1}\n' +
    'or;qu;{0}, {1};{0}, {1};{0}, utaq {1};{0} utaq {1}\n' +
    'or;rm yrl;{0}, {1};{0}, {1};{0} u {1};{0} u {1}\n' +
    'or;ro;{0}, {1};{0}, {1};{0} sau {1};{0} sau {1}\n' +
    'or;sd sd-arab-in;{0}, {1};{0}, {1};{0}, \u064a\u0627 {1};{0} \u064a\u0627 {1}\n' +
    'or;shn;{0}\u104a {1};{0}\u104a {1};{0}\u104a \u1081\u102d\u102f\u101d\u103a {1};{0} \u1081\u102d\u102f\u101d\u103a {1}\n' +
    'or;si;{0}, {1};{0}, {1};{0}, \u0dc4\u0ddd {1};{0} \u0dc4\u0ddd {1}\n' +
    'or;sk;{0}, {1};{0}, {1};{0} alebo {1};{0} alebo {1}\n' +
    'or;sl;{0}, {1};{0}, {1};{0} ali {1};{0} ali {1}\n' +
    'or;so;{0}, {1};{0}, {1};{0} ama {1};{0} ama {1}\n' +
    'or;sq;{0}, {1};{0}, {1};{0} ose {1};{0} ose {1}\n' +
    'or;sw;{0}, {1};{0}, {1};{0} au {1};{0} au {1}\n' +
    'or;syr;{0} \u0710\u0718 {1};{0} \u0710\u0718 {1};{0} \u0710\u0718 {1};{0} \u0710\u0718 {1}\n' +
    'or;ta;{0}, {1};{0}, {1};{0} \u0b85\u0bb2\u0bcd\u0bb2\u0ba4\u0bc1 {1};{0} \u0b85\u0bb2\u0bcd\u0bb2\u0ba4\u0bc1 {1}\n' +
    'or;te;{0}, {1};{0}, {1};{0} \u0c32\u0c47\u0c26\u0c3e {1};{0} \u0c32\u0c47\u0c26\u0c3e {1}\n' +
    'or;tg tg-cyrl-pk;{0}, {1};{0}, {1};{0}, \u0451 {1};{0}, \u0451 {1}\n' +
    'or;th;{0}, {1};{0}, {1};{0} \u0e2b\u0e23\u0e37\u0e2d {1};{0} \u0e2b\u0e23\u0e37\u0e2d {1}\n' +
    'or;ti;{0}\u1363 {1};{0}\u1363 {1};{0} \u12c8\u12ed {1};{0} \u12c8\u12ed {1}\n' +
    'or;tk;{0}, {1};{0}, {1};{0} \u00fda-da {1};{0} \u00fda-da {1}\n' +
    'or;to;{0} p\u0113 {1};{0} p\u0113 {1};{0} p\u0113 {1};{0} p\u0113 {1}\n' +
    'or;tr;{0}, {1};{0}, {1};{0} veya {1};{0} veya {1}\n' +
    'or;tt;{0}, {1};{0}, {1};{0}, \u044f\u043a\u0438 {1};{0} \u044f\u043a\u0438 {1}\n' +
    'or;uk;{0}, {1};{0}, {1};{0} \u0430\u0431\u043e {1};{0} \u0430\u0431\u043e {1}\n' +
    'or;ur;{0}\u060c {1};{0}\u060c {1};{0}\u060c \u06cc\u0627 {1};{0} \u06cc\u0627 {1}\n' +
    'or;uz uz-latn-af uz-latn-cn;{0}, {1};{0}, {1};{0} yoki {1};{0} yoki {1}\n' +
    'or;vi;{0}, {1};{0}, {1};{0} ho\u1eb7c {1};{0} ho\u1eb7c {1}\n' +
    'or;yo;{0}, {1};{0}, {1};{0}, tabi {1};{0} t\u00e0b\u00ed {1}\n' +
    'or;yue;{0}\u3001{1};{0}\u3001{1};{0} \u6216 {1};{0} \u6216 {1}\n' +
    'or;zh;{0}\u3001{1};{0}\u3001{1};{0}\u6216{1};{0}\u6216{1}\n' +
    'unit;ak;{0}, {1};{0}, {1};{0}, ne {1};{0} ne {1}\n' +
    'unit;am;{0}\u1363 {1};{0}\u1363 {1};{0} \u12a5\u1293 {1};{0} \u12a5\u1293 {1}\n' +
    'unit;ar;{0}\u060c \u0648{1};{0}\u060c \u0648{1};{0}\u060c \u0648{1};{0} \u0648{1}\n' +
    'unit;ast lld;{0}, {1};{0}, {1};{0} y {1};{0} y {1}\n' +
    'unit;ba;{0}, {1};{0}, {1};{0} \u04bb\u04d9\u043c {1};{0} \u04bb\u04d9\u043c {1}\n' +
    'unit;be cv ja kk kk-cyrl-af kk-cyrl-cn kk-cyrl-ir kk-cyrl-mn km ko mn mn-cyrl-cn ru tr uz uz-latn-af uz-latn-cn yue zh-au zh-bn zh-gb zh-gf zh-hant zh-hk zh-id zh-mo zh-pa zh-pf zh-ph zh-sr zh-th zh-tw zh-us zh-vn;{0} {1};{0} {1};{0} {1};{0} {1}\n' +
    'unit;bg bs-cyrl mk sr sr-cyrl-me sr-cyrl-ro sr-cyrl-tr;{0}, {1};{0}, {1};{0} \u0438 {1};{0} \u0438 {1}\n' +
    'unit;blo sw;{0}, {1};{0}, {1};{0} na {1};{0} na {1}\n' +
    'unit;brx;{0}, {1};{0}, {1};{0}, \u0906\u0930\u094b {1};{0} \u0906\u0930\u094b {1}\n' +
    'unit;bs ca hr kea pl sr-latn sr-me sr-ro sr-tr;{0}, {1};{0}, {1};{0} i {1};{0} i {1}\n' +
    'unit;cs;{0}, {1};{0}, {1};{0} a\u00a0{1};{0} a\u00a0{1}\n' +
    'unit;csw;{0}, {1};{0}, {1};{0}, {1};{0} \u140a\u1420\u1418 {1}\n' +
    'unit;da is nb no;{0}, {1};{0}, {1};{0} og {1};{0} og {1}\n' +
    'unit;de;{0}, {1};{0}, {1};{0} und {1};{0}, {1}\n' +
    'unit;doi;{0}, {1};{0}, {1};{0}, \u0924\u0947 {1};{0} \u0924\u0947 {1}\n' +
    'unit;dsb hsb;{0}, {1};{0}, {1};{0} a {1};{0} a {1}\n' +
    'unit;ee;{0}, {1};{0}, {1};{0}, kple {1};{0} kple {1}\n' +
    'unit;es;{0}, {1};{0}, {1};{0} y {1}|i|{0} e {1};{0} y {1}|i|{0} e {1}\n' +
    'unit;eu;{0}, {1};{0}, {1};{0} eta {1};{0} eta {1}\n' +
    'unit;fa;{0}\u060c\u200f {1};{0}\u060c\u200f {1};{0}\u060c \u0648 {1};{0} \u0648 {1}\n' +
    'unit;ff-adlm;{0}\u2e41 {1};{0}, {1};{0} \ud83a\udd2b {1};{0} \ud83a\udd2b {1}\n' +
    'unit;fi;{0}, {1};{0}, {1};{0} ja {1};{0} ja {1}\n' +
    'unit;fo;{0}, {1};{0}, {1};{0} og {1};{0}, {1}\n' +
    'unit;fr;{0}, {1};{0}, {1};{0} et {1};{0} et {1}\n' +
    'unit;fy;{0}, {1};{0}, {1};{0}, {1};{0} en {1}\n' +
    'unit;ga gd;{0}, {1};{0}, {1};{0} agus {1};{0} agus {1}\n' +
    'unit;gl it pt sc scn sq vec;{0}, {1};{0}, {1};{0} e {1};{0} e {1}\n' +
    'unit;gu;{0}, {1};{0}, {1};{0}, {1};{0} \u0a85\u0aa8\u0ac7 {1}\n' +
    'unit;hi-latn;{0}, {1};{0}, {1};{0}, aur {1};{0} aur {1}\n' +
    'unit;hi;{0}, {1};{0}, {1};{0} \u0914\u0930 {1};{0} \u0914\u0930 {1}\n' +
    'unit;hu;{0}, {1};{0}, {1};{0} \u00e9s {1};{0} \u00e9s {1}\n' +
    'unit;hy;{0}, {1};{0}, {1};{0} \u0587 {1};{0} \u0587 {1}\n' +
    'unit;ie;{0}, {1};{0}, {1};{0}, {1};{0} e {1}\n' +
    'unit;ii;{0}\u3001{1};{0}\u3001{1};{0}\ua30b\ua180{1};{0}\ua30b\ua180{1}\n' +
    'unit;kek;{0}, {1};{0}, {1};{0}, ut {1};{0} ut {1}\n' +
    'unit;kgp;{0}, {1};{0}, {1};{0} kar {1};{0} kar {1}\n' +
    'unit;kk-af kk-arab kk-cn kk-ir kk-mn;{0}\u060c {1};{0}\u060c {1};{0}\u060c {1};{0}\u060c {1}\n' +
    'unit;ks-deva;{0}, {1};{0}, {1};{0}, \u0924\u093f {1};{0} \u0924\u093f {1}\n' +
    'unit;ks;{0}\u060c {1};{0}\u060c {1};{0}\u060c \u062a\u0655\u06c1 {1};{0} \u062a\u0655\u06c1 {1}\n' +
    'unit;ku ku-latn-am ku-latn-az ku-latn-ge ku-latn-iq ku-latn-ir ku-latn-lb ku-latn-tm;{0}, {1};{0}, {1};{0} \u00fb {1};{0} \u00fb {1}\n' +
    'unit;ku-am ku-arab ku-az ku-cyrl ku-ge ku-iq ku-ir ku-lb ku-tm mn-cn mn-mong sd-deva sd-in tg-arab tg-pk ug-cyrl ug-kz ug-mn und uz-af uz-arab uz-cn uz-cyrl;{0}, {1};{0}, {1};{0}, {1};{0}, {1}\n' +
    'unit;kxv-deva;{0}, {1};{0}, {1};{0}, \u0911\u0921\u093c\u0947 {1};{0} \u0911\u0921\u093c\u0947 {1}\n' +
    'unit;kxv-orya;{0}, {1};{0}, {1};{0}, \u0b05\u0b21\u0b3c\u0b47 {1};{0} \u0b05\u0b21\u0b3c\u0b47 {1}\n' +
    'unit;kxv-telu;{0}, {1};{0}, {1};{0}, \u0c2e\u0c30\u0c3f\u0c2f\u0c41 {1};{0} \u0c2e\u0c30\u0c3f\u0c2f\u0c41 {1}\n' +
    'unit;lt;{0} {1};{0} {1};{0} ir {1};{0} ir {1}\n' +
    'unit;lv;{0}, {1};{0}, {1};{0} un {1};{0} un {1}\n' +
    'unit;mai;{0}, {1};{0}, {1};{0}, \u0914\u0930 {1};{0} \u0914\u0930 {1}\n' +
    'unit;mni;{0}, {1};{0}, {1};{0} \u0985\u09ae\u09b8\u09c1\u0982 {1};{0} \u0985\u09ae\u09b8\u09c1\u0982 {1}\n' +
    'unit;mt;{0}, {1};{0}, {1};{0}, u {1};{0} u {1}\n' +
    'unit;my;{0}\u104a {1};{0}\u104a {1};{0}\u104a {1};{0}\u104a {1}\n' +
    'unit;nl;{0}, {1};{0}, {1};{0} en {1};{0} en {1}\n' +
    'unit;ps;{0}, {1};{0}, {1};{0}, {1};{0} \u0627\u0648 {1}\n' +
    'unit;ro;{0}, {1};{0}, {1};{0}, {1};{0} \u0219i {1}\n' +
    'unit;sa;{0}, {1};{0}, {1};{0}, \u0924\u0925\u093e {1};{0} \u0924\u0925\u093e {1}\n' +
    'unit;sah;{0}, {1};{0}, {1};{0} \u0443\u043e\u043d\u043d\u0430 {1};{0} \u0443\u043e\u043d\u043d\u0430 {1}\n' +
    'unit;sd sd-arab-in;{0}\u060c {1};{0}\u060c {1};{0}, {1};{0}\u060c {1}\n' +
    'unit;shn;{0}\u104a {1};{0}\u104a {1};{0} \u101c\u1084\u1088 {1};{0} \u101c\u1084\u1088 {1}\n' +
    'unit;si;{0}, {1};{0}, {1};{0}, \u0dc3\u0dc4 {1};{0} \u0dc3\u0dc4 {1}\n' +
    'unit;sl;{0}, {1};{0}, {1};{0} in {1};{0} in {1}\n' +
    'unit;so;{0}, {1};{0}, {1};{0}, {1};{0} iyo {1}\n' +
    'unit;su;{0}, {1};{0}, {1};{0}, sareng {1};{0} sareng {1}\n' +
    'unit;syr;{0} \u0718{1};{0} \u0718{1};{0} \u0718{1};{0} \u0718{1}\n' +
    'unit;tg tg-cyrl-pk;{0}, {1};{0}, {1};{0}, {1};{0} \u0432\u0430 {1}\n' +
    'unit;th;{0} {1};{0} {1};{0} \u0e41\u0e25\u0e30 {1};{0} \u0e41\u0e25\u0e30 {1}\n' +
    'unit;ti;{0}\u1363 {1};{0}\u1363 {1};{0}\u1363 {1};{0}\u1363 {1}\n' +
    'unit;to;{0}, {1};{0}, {1};{0}, {1};{0} mo e {1}\n' +
    'unit;ug ug-arab-kz ug-arab-mn;{0}, {1};{0}, {1};{0}, and {1};{0} and {1}\n' +
    'unit;uk;{0}, {1};{0}, {1};{0} \u0456 {1};{0} \u0456 {1}\n' +
    'unit;ur;{0}, {1};{0}, {1};{0}\u060c \u0627\u0648\u0631 {1};{0}\u060c {1}\n' +
    'unit;yo;{0}, {1};{0}, {1};{0}, {1};{0} \u00e0ti{1}\n' +
    'unit;yrl;{0}, {1};{0}, {1};{0} asu\u00ed {1};{0} asu\u00ed {1}\n' +
    'unit;zh zh-hans-au zh-hans-bn zh-hans-gb zh-hans-gf zh-hans-hk zh-hans-id zh-hans-mo zh-hans-pa zh-hans-pf zh-hans-ph zh-hans-sr zh-hans-th zh-hans-tw zh-hans-us zh-hans-vn;{0}{1};{0}{1};{0}{1};{0}{1}\n';
