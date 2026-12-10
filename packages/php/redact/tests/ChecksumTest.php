<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Checksum;
use PHPUnit\Framework\TestCase;

final class ChecksumTest extends TestCase
{
    /**
     * The example of each country in SWIFT's IBAN Registry. Three of them, Nicaragua's, Russia's and
     * São Tomé's, carry check digits that do not hold, so theirs are worked out again here.
     */
    private const array EXAMPLES = [
        'AD1200012030200359100100', 'AE070331234567890123456', 'AL47212110090000000235698741',
        'AT611904300234573201', 'AZ21NABZ00000000137010001944', 'BA391290079401028494', 'BE68539007547034',
        'BG80BNBG96611020345678', 'BH67BMAG00001299123456', 'BI4210000100010000332045181',
        'BR1800360305000010009795493C1', 'BY13NBRB3600900000002Z00AB00', 'CH9300762011623852957',
        'CR05015202001026284066', 'CY17002001280000001200527600', 'CZ6508000000192000145399',
        'DE89370400440532013000', 'DJ2100010000000154000100186', 'DK5000400440116243',
        'DO28BAGR00000001212453611324', 'EE382200221020145685', 'EG380019000500000000263180002',
        'ES9121000418450200051332', 'FI2112345600000785', 'FK88SC123456789012', 'FO6264600001631634',
        'FR1420041010050500013M02606', 'GB29NWBK60161331926819', 'GE29NB0000000101904917',
        'GI75NWBK000000007099453', 'GL8964710001000206', 'GR1601101250000000012300695',
        'GT82TRAJ01020000001210029690', 'HN88CABF00000000000250005469', 'HR1210010051863000160',
        'HU42117730161111101800000000', 'IE29AIBK93115212345678', 'IL620108000000099999999',
        'IQ98NBIQ850123456789012', 'IS140159260076545510730339', 'IT60X0542811101000000123456',
        'JO94CBJO0010000000000131000302', 'KW81CBKU0000000000001234560101', 'KZ86125KZT5004100100',
        'LB62099900000001001901229114', 'LC55HEMM000100010012001200023015', 'LI21088100002324013AA',
        'LT121000011101001000', 'LU280019400644750000', 'LV80BANK0000435195001', 'LY83002048000020100120361',
        'MC5811222000010123456789030', 'MD24AG000225100013104168', 'ME25505000012345678951',
        'MK07250120000058984', 'MN121234123456789123', 'MR1300020001010000123456753',
        'MT84MALT011000012345MTLCAST001S', 'MU17BOMM0101101030300200000MUR', 'NI45BAPR00000013000003558124',
        'NL91ABNA0417164300', 'NO9386011117947', 'OM810180000001299123456', 'PK36SCBL0000001123456702',
        'PL61109010140000071219812874', 'PS92PALS000000000400123456702', 'PT50000201231234567890154',
        'QA58DOHB00001234567890ABCDEFG', 'RO49AAAA1B31007593840000', 'RS35260005601001611379',
        'RU0304452522540817810538091310419', 'SA0380000000608010167519', 'SC18SSCB11010000000000001497USD',
        'SD2129010501234001', 'SE4550000000058398257466', 'SI56263300012039086', 'SK3112000000198742637541',
        'SM86U0322509800000000270100', 'SO211000001001000100141', 'ST32000200010192194210112',
        'SV62CENR00000000000000700025', 'TL380080012345678910157', 'TN5910006035183598478831',
        'TR330006100519786457841326', 'UA213223130000026007233566001', 'VA59001123000012345678',
        'VG96VPVG0000012345678901', 'XK051212012345678906', 'YE15CBYE0001018861234567891234',
    ];

    public function testEachCountryHasItsExampleAndItsLength(): void
    {
        self::assertSame(
            array_keys(Checksum::IBAN_LENGTHS),
            array_map(static fn(string $example): string => substr($example, 0, 2), self::EXAMPLES),
        );
        foreach (self::EXAMPLES as $example) {
            self::assertSame(Checksum::IBAN_LENGTHS[substr($example, 0, 2)], \strlen($example), $example);
            self::assertSame($example, self::kept(Checksum::Iban, $example));
            $printed = implode(' ', str_split($example, 4));
            self::assertSame($printed, self::kept(Checksum::Iban, $printed));
        }
    }

    public function testAnIbanWithACharacterChangedOrTwoSwappedIsNone(): void
    {
        foreach (self::EXAMPLES as $example) {
            for ($at = 4; $at < \strlen($example); ++$at) {
                $changed = $example;
                $changed[$at] = $example[$at] === '1' ? '2' : '1';
                self::assertNull(Checksum::Iban->kept($changed), "{$example} at {$at}");
            }
            if ($example[2] !== $example[3]) {
                $swapped = substr($example, 0, 2) . $example[3] . $example[2] . substr($example, 4);
                self::assertNull(Checksum::Iban->kept($swapped), $example);
            }
        }
    }

    public function testWhatFollowsAnIbanInGroupsIsLeft(): void
    {
        $belgian = 'BE68 5390 0754 7034';
        self::assertSame($belgian, self::kept(Checksum::Iban, "{$belgian} 2026"));
        self::assertSame($belgian, self::kept(Checksum::Iban, "{$belgian} "));
        $dutch = 'NL91 ABNA 0417 1643 00';
        self::assertSame($dutch, self::kept(Checksum::Iban, "{$dutch} EUR"));
        $electronic = 'NL91ABNA0417164300';
        self::assertSame($electronic, self::kept(Checksum::Iban, "{$electronic} EUR"));
    }

    public function testOnlyAWholeIbanOfItsCountryInCapitalsIsOne(): void
    {
        $near = [
            // Longer than its country's IBAN, and shorter.
            'NL91ABNA04171643001',
            'NL91ABNA041716430',
            'NL91 ABNA 0417 1643 0012',
            // Glued to what follows it.
            'BE68539007547034x',
            // A space that is not between groups of four, and two.
            'NL91 ABN A0417164300',
            'NL91  ABNA 0417 1643 00',
            // In small letters, with no check digits, and with letters for them.
            'nl91abna0417164300',
            'NLABABNA0417164300',
            'NL9IABNA0417164300',
            'NL0SABNA0417164300',
            // No country, or one with no IBANs: the RF of a creditor's reference is checked by the
            // same sum.
            'US64SVBKUS6S3300958879',
            'RF18539007547034',
            'N',
            '',
            "NL91ABNA0417164300\u{e9}",
        ];
        foreach ($near as $text) {
            self::assertNull(Checksum::Iban->kept($text), $text);
        }
    }

    public function testABsnIsNineDigitsThatPassTheElevenTest(): void
    {
        foreach (['111222333', '123456782', '999999990', '000000012'] as $bsn) {
            self::assertSame($bsn, self::kept(Checksum::Bsn, $bsn));
        }
        $near = ['123456789', '123456781', '000000000', '12345678', '1234567820', '0123456782', '12345678a',
            '1234.56.782', '', '12345678 '];
        foreach ($near as $text) {
            self::assertNull(Checksum::Bsn->kept($text), $text);
        }
    }

    public function testAChecksumIsNamedAsEveryLanguageNamesIt(): void
    {
        $names = array_map(static fn(Checksum $checksum): string => $checksum->value, Checksum::cases());
        self::assertSame(['iban', 'bsn'], $names);
        self::assertNull(Checksum::tryFrom('IBAN'));
    }

    private static function kept(Checksum $checksum, string $found): ?string
    {
        $kept = $checksum->kept($found);

        return $kept === null ? null : substr($found, 0, $kept);
    }
}
