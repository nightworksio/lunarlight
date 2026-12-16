<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Ident\Dialling;
use Lunarlight\Ident\Gtin;
use Lunarlight\Ident\Iban;
use Lunarlight\Ident\IdentError;
use Lunarlight\Ident\Kvk;
use Lunarlight\Ident\Phone;
use Lunarlight\Ident\Postcode;
use Lunarlight\Ident\Reason;
use Lunarlight\Ident\Sums;
use Lunarlight\Ident\Vat;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/ident/`, answered by the extension's classes as the crate's own runner
 * answers it. A case's kind is told by its first directory; the shapes are written at the head of
 * `crates/lunarlight-ident/tests/vectors.rs`.
 */
final class IdentVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'ident';

    protected function answer(Input $input): array
    {
        $kind = strstr((string) $this->dataName(), '/', true);

        try {
            return $kind === 'vat' ? self::vat($input) : ['ok' => match ($kind) {
                'dialling' => self::held(self::dialling($input)),
                'date' => Sums::realDate($input->number('year'), $input->number('month'), $input->number('day')),
                'eleven' => Sums::elevenTest($input->text('text')),
                'mod97' => Sums::mod97And10($input->text('text')),
                'gtin' => self::gtin(Gtin::read($input->text('text'))),
                'iban' => self::iban(Iban::read($input->text('text'))),
                'kvk' => ['written' => Kvk::read($input->text('text'))->text],
                'postcode' => self::postcode(Postcode::read($input->text('text'))),
                'phone' => self::phone($input),
                default => throw new RuntimeException("no kind of case {$kind}"),
            }];
        } catch (IdentError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** The plan `given` names, `{ code, trunk?, exit? }`, or null for one that is none. */
    private static function dialling(Input $given): ?Dialling
    {
        $plan = Dialling::of($given->number('code'));
        $trunk = $given->maybe('trunk');
        if ($trunk !== null) {
            $plan = $plan?->withTrunk($trunk);
        }
        $exit = $given->maybe('exit');
        if ($exit !== null) {
            $plan = $plan?->withExit($exit);
        }

        return $plan;
    }

    /** The plan `given` names, which the vector says is one. */
    private static function plan(Input $given): Dialling
    {
        return self::dialling($given) ?? throw new RuntimeException('the vector names no plan');
    }

    /** @return ?array<string, mixed> */
    private static function held(?Dialling $plan): ?array
    {
        return $plan === null ? null : ['code' => $plan->code, 'trunk' => $plan->trunk, 'exit' => $plan->exit];
    }

    /** @return array<string, mixed> */
    private static function gtin(Gtin $gtin): array
    {
        return ['written' => $gtin->text, 'fourteen' => $gtin->fourteen(), 'restricted' => $gtin->restricted()?->value];
    }

    /** @return array<string, mixed> */
    private static function iban(Iban $iban): array
    {
        return [
            'written' => $iban->text,
            'printed' => $iban->printed(),
            'country' => $iban->country,
            'bban' => $iban->bban,
        ];
    }

    /**
     * What a VAT case answers: the number of the case, of the country whose ISO code it names where
     * it names one, and a code that names no country with VAT numbers refused as `country`, as the
     * crate's runner refuses it.
     *
     * @return array<string, mixed>
     */
    private static function vat(Input $input): array
    {
        $text = $input->text('text');
        $iso = $input->maybe('country');
        if ($iso === null) {
            $vat = Vat::read($text);
        } else {
            $country = Vat::countryOfIso($iso);
            if ($country === null) {
                return ['error' => Reason::Country->value];
            }
            $vat = Vat::readIn($country, $text);
        }

        return ['ok' => [
            'written' => $vat->text,
            'country' => $vat->country->value,
            'iso' => $vat->country->iso(),
            'number' => $vat->number,
        ]];
    }

    /** @return array<string, mixed> */
    private static function postcode(Postcode $postcode): array
    {
        return ['written' => $postcode->text, 'digits' => $postcode->digits, 'letters' => $postcode->letters];
    }

    /** @return array<string, mixed> */
    private static function phone(Input $input): array
    {
        $text = $input->text('text');
        $phone = $input->has('plan') ? Phone::readIn($text, self::plan($input->object('plan'))) : Phone::read($text);
        $answer = ['written' => $phone->text, 'digits' => $phone->digits];
        if ($input->has('from')) {
            $answer['dialled'] = $phone->dialledFrom(self::plan($input->object('from')));
        }

        return $answer;
    }
}
