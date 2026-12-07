// `crates/lunarlight-messageformat/data/locales.txt`, which every implementation reads: what this
// package uses of CLDR, which Unicode releases under the Unicode License V3. The README beside the
// file says what its lines hold, and a test holds this to it. Take a newer CLDR there, and copy the
// file in here whole.

/** The plural rules of each language, which are written from right to left, and percentages. */
export const LOCALES: string =
    'cldr;49\n' +
    'cardinal;af an asa az bal bem bez bg brx ce cgg chr ckb dv ee el eo eu fo fur gsw ha haw hu jgo jmc ka kaj kcg kk kkj kl ks ksb ku ky lb lg mas mgo ml mn mr nah nb nd ne nn nnh no nr ny nyn om or os pap ps rm rof rwk saq sd sdh seh sn so sq ss ssy st syr ta te teo tig tk tn tr ts ug uz ve vo vun wae xh xog;one 1 n=1;other 0\n' +
    'cardinal;ak bho csw guw ln mg nso pa ti wa;one 0 n=0..1;other 2\n' +
    'cardinal;am as bn doi fa gu hi kn kok pcm tg vi zu;one 0 i=0|n=1;other 2\n' +
    'cardinal;ar ars;zero 0 n=0;one 1 n=1;two 2 n=2;few 3 n%100=3..10;many 11 n%100=11..99;other 100\n' +
    'cardinal;ast de en et fi fy ia ie io lij nl sc sv sw ur yi;one 1 i=1&v=0;other 0\n' +
    'cardinal;be;one 1 n%10=1&n%100!=11;few 2 n%10=2..4&n%100!=12..14;many 0 n%10=0|n%10=5..9|n%100=11..14;other 0.1\n' +
    'cardinal;blo cv ksh;zero 0 n=0;one 1 n=1;other 2\n' +
    'cardinal;br;one 1 n%10=1&n%100!=11,71,91;two 2 n%10=2&n%100!=12,72,92;few 3 n%10=3..4,9&n%100!=10..19,70..79,90..99;many 1000000 n!=0&n%1000000=0;other 0\n' +
    'cardinal;bs hr sh sr;one 1 v=0&i%10=1&i%100!=11|f%10=1&f%100!=11;few 2 v=0&i%10=2..4&i%100!=12..14|f%10=2..4&f%100!=12..14;other 0\n' +
    'cardinal;ca gl it lld pt-ao pt-ch pt-cv pt-fr pt-gq pt-gw pt-lu pt-mo pt-mz pt-pt pt-st pt-tl scn vec;one 1 i=1&v=0;many 1000000 e=0&i!=0&i%1000000=0&v=0|e!=0..5;other 0\n' +
    'cardinal;ceb fil tl;one 0 v=0&i=1,2,3|v=0&i%10!=4,6,9|v!=0&f%10!=4,6,9;other 4\n' +
    'cardinal;cs sk;one 1 i=1&v=0;few 2 i=2..4&v=0;many 0.0 v!=0;other 0\n' +
    'cardinal;cy;zero 0 n=0;one 1 n=1;two 2 n=2;few 3 n=3;many 6 n=6;other 4\n' +
    'cardinal;da;one 1 n=1|t!=0&i=0,1;other 0\n' +
    'cardinal;dsb hsb;one 1 v=0&i%100=1|f%100=1;two 2 v=0&i%100=2|f%100=2;few 3 v=0&i%100=3..4|f%100=3..4;other 0\n' +
    'cardinal;es;one 1 n=1;many 1000000 e=0&i!=0&i%1000000=0&v=0|e!=0..5;other 0\n' +
    'cardinal;ff hy kab;one 0 i=0,1;other 2\n' +
    'cardinal;fr pt;one 0 i=0..1;many 1000000 e=0&i!=0&i%1000000=0&v=0|e!=0..5;other 2\n' +
    'cardinal;ga;one 1 n=1;two 2 n=2;few 3 n=3..6;many 7 n=7..10;other 0\n' +
    'cardinal;gd;one 1 n=1,11;two 2 n=2,12;few 3 n=3..10,13..19;other 0\n' +
    'cardinal;gv;one 1 v=0&i%10=1;two 2 v=0&i%10=2;few 0 v=0&i%100=0,20,40,60,80;many 0.0 v!=0;other 3\n' +
    'cardinal;he;one 1 i=1&v=0|i=0&v!=0;two 2 i=2&v=0;other 0\n' +
    'cardinal;is;one 1 t=0&i%10=1&i%100!=11|t%10=1&t%100!=11;other 0\n' +
    'cardinal;iu naq sat se sma smi smj smn sms;one 1 n=1;two 2 n=2;other 0\n' +
    'cardinal;kw;zero 0 n=0;one 1 n=1;two 2 n%100=2,22,42,62,82|n%1000=0&n%100000=1000..20000,40000,60000,80000|n!=0&n%1000000=100000;few 3 n%100=3,23,43,63,83;many 21 n!=1&n%100=1,21,41,61,81;other 4\n' +
    'cardinal;lag;zero 0 n=0;one 1 i=0,1&n!=0;other 2\n' +
    'cardinal;lt;one 1 n%10=1&n%100!=11..19;few 2 n%10=2..9&n%100!=11..19;many 0.1 f!=0;other 0\n' +
    'cardinal;lv prg;zero 0 n%10=0|n%100=11..19|v=2&f%100=11..19;one 1 n%10=1&n%100!=11|v=2&f%10=1&f%100!=11|v!=2&f%10=1;other 2\n' +
    'cardinal;mk;one 1 v=0&i%10=1&i%100!=11|f%10=1&f%100!=11;other 0\n' +
    'cardinal;mo ro;one 1 i=1&v=0;few 0 v!=0|n=0|n!=1&n%100=1..19;other 20\n' +
    'cardinal;mt;one 1 n=1;two 2 n=2;few 0 n=0|n%100=3..10;many 11 n%100=11..19;other 20\n' +
    'cardinal;pl;one 1 i=1&v=0;few 2 v=0&i%10=2..4&i%100!=12..14;many 0 v=0&i!=1&i%10=0..1|v=0&i%10=5..9|v=0&i%100=12..14;other 0.0\n' +
    'cardinal;ru uk;one 1 v=0&i%10=1&i%100!=11;few 2 v=0&i%10=2..4&i%100!=12..14;many 0 v=0&i%10=0|v=0&i%10=5..9|v=0&i%100=11..14;other 0.0\n' +
    'cardinal;sgs;one 1 n%10=1&n%100!=11;two 2 n=2;few 3 n!=2&n%10=2..9&n%100!=11..19;many 0.1 f!=0;other 0\n' +
    'cardinal;shi;one 0 i=0|n=1;few 2 n=2..10;other 11\n' +
    'cardinal;si;one 0 n=0,1|i=0&f=1;other 2\n' +
    'cardinal;sl;one 1 v=0&i%100=1;two 2 v=0&i%100=2;few 3 v=0&i%100=3..4|v!=0;other 0\n' +
    'cardinal;tzm;one 0 n=0..1|n=11..99;other 2\n' +
    'ordinal;af;few 2 i%100=2..19;other 0\n' +
    'ordinal;as bn;one 1 n=1,5,7,8,9,10;two 2 n=2,3;few 4 n=4;many 6 n=6;other 0\n' +
    'ordinal;az;one 1 i%10=1,2,5,7,8|i%100=20,50,70,80;few 3 i%10=3,4|i%1000=100,200,300,400,500,600,700,800,900;many 0 i=0|i%10=6|i%100=40,60,90;other 9\n' +
    'ordinal;bal fil fr ga hy lo mo ms ro tl vi;one 1 n=1;other 0\n' +
    'ordinal;be;few 2 n%10=2,3&n%100!=12,13;other 0\n' +
    'ordinal;bg;one 1 i%10=1&i%100!=11;two 2 i%10=2&i%100!=12;few 3 i%10=3,4&i%100!=13,14;other 0\n' +
    'ordinal;blo;zero 0 i=0;one 1 i=1;few 2 i=2,3,4,5,6;other 7\n' +
    'ordinal;ca;one 1 n=1,3;two 2 n=2;few 4 n=4;other 0\n' +
    'ordinal;cy;zero 0 n=0,7,8,9;one 1 n=1;two 2 n=2;few 3 n=3,4;many 5 n=5,6;other 10\n' +
    'ordinal;en;one 1 n%10=1&n%100!=11;two 2 n%10=2&n%100!=12;few 3 n%10=3&n%100!=13;other 0\n' +
    'ordinal;es;one 1 n%10=1,3&n%100!=11;other 0\n' +
    'ordinal;gd;one 1 n=1,11;two 2 n=2,12;few 3 n=3,13;other 0\n' +
    'ordinal;gu hi;one 1 n=1;two 2 n=2,3;few 4 n=4;many 6 n=6;other 0\n' +
    'ordinal;hu;one 1 n=1,5;other 0\n' +
    'ordinal;it lld sc vec;many 8 n=11,8,80,800;other 0\n' +
    'ordinal;ka;one 1 i=1;many 0 i=0|i%100=2..20,40,60,80;other 21\n' +
    'ordinal;kk;many 6 n%10=6|n%10=9|n%10=0&n!=0;other 0\n' +
    'ordinal;kok mr;one 1 n=1;two 2 n=2,3;few 4 n=4;other 0\n' +
    'ordinal;kw;one 1 n=1..4|n%100=1..4,21..24,41..44,61..64,81..84;many 5 n=5|n%100=5;other 0\n' +
    'ordinal;lij scn;many 8 n=11,8,80..89,800..899;other 0\n' +
    'ordinal;mk;one 1 i%10=1&i%100!=11;two 2 i%10=2&i%100!=12;many 7 i%10=7,8&i%100!=17,18;other 0\n' +
    'ordinal;ne;one 1 n=1..4;other 0\n' +
    'ordinal;or;one 1 n=1,5,7..9;two 2 n=2,3;few 4 n=4;many 6 n=6;other 0\n' +
    'ordinal;sq;one 1 n=1;many 4 n%10=4&n%100!=14;other 0\n' +
    'ordinal;sv;one 1 n%10=1,2&n%100!=11,12;other 0\n' +
    'ordinal;tk;few 6 n%10=6,9|n=10;other 0\n' +
    'ordinal;uk;few 3 n%10=3&n%100!=13;other 0\n' +
    'rtl-script;adlm arab armi avst chrs cprt elym gara hatr hebr hung khar lydi mand mani mend merc mero narb nbat nkoo orkh ougr palm phli phlp phnx prti rohg samr sarb sidt sogd sogo syrc thaa yezi\n' +
    'rtl;aao abh abv acm acq acw acx adf ae aeb aec aee aeq afb aib aii aij aiq amw apc apd ar arc arq ars ary arz ask atn auj auz avd avl ayh ayl ayn ayp az-iq az-ir azb bal bdz bej bft bgn bgp bhe bhm bhn bjf bjm bqi brh brk bsh bsk chg cja ckb clh czk dcc def deh dgl dmk dml dv ecy esh fa fay faz fia fub gbz ggg gha ghr gig gjk gju glh glk grr gwc gwf gwt gzi ha-cm ha-sd hac haz hbo he hkh hnd hno hoh hrt hrz hss huy isk itk iw jad jat jbe jbn jdg ji jnd jog jpa jpr jrb jye kbu kby kcy kfm khw kk-af kk-cn kk-ir kk-mn klj kmz kqd ks ktl ku-iq ku-ir ku-lb kvx kxp ky-cn lad lah lhs lki lrc lrk lrl lsa lsd lss luv luz mby mde mey mfa mfi mhj mid mki mnj ms-cc mve mvy myz mzb mzn nli nlm nqo ntz nyq oar obm odk omy oru ota otk oui pa-pk pal pbt pgd phl phn phr phv plk prc prd prx ps psh psi pst qxq rdb rhg rmt sam sbn scl sd sdb sdf sdg sdh sds sgr sgy shd shm shu shv siy siz skr smp smy sog sqo sqt srh srz ssh sts swb syc syn syr tg-pk tjo tks tmr tov tra trg trm trw ug ur ush uz-af uzs vaf vgr vmh wbk wne wni wsv xco xhe xka xkc xkj xkp xld xly xmn xmr xna xpr xsa xsd xvi ydg yhd yi yih yud zba zdj zrp zum\n' +
    'ltr;mey-sn sd-in ug-kz ug-mn\n' +
    'percent;ar;0\u200e%\u200e\n' +
    'percent;ar-bh ar-dj ar-eg ar-er ar-il ar-iq ar-jo ar-km ar-kw ar-lb ar-mr ar-om ar-ps ar-qa ar-sa ar-sd ar-so ar-ss ar-sy ar-td ar-ye sd;0\u066a\u061c\n' +
    'percent;bas be br bua ca ce cs cv da de dsb dua dz en-at en-de en-dk en-fi en-no en-se es fi fo fr gl gsw hr hsb kl ksh lb lt mk nb nds nn no qu rn ro ru se sk sl smn sv tk tt zgh;0\u00a0%\n' +
    'percent;blo eu;%\u00a00\n' +
    'percent;ckb;0\u00a0\u066a\n' +
    'percent;de-ch de-li es-ar es-bo es-br es-bz es-cl es-co es-cr es-cu es-do es-ec es-gt es-hn es-mx es-ni es-pa es-pe es-pr es-py es-sv es-us es-uy es-ve fr-ch;0%\n' +
    'percent;fa ks lrc mzn ps ur;0\u066a\n' +
    'percent;ku tr;%0\n' +
    'percent;oc;0\u202f%\n';
