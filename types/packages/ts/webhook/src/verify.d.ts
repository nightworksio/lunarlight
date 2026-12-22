import { type Scheme, type Vendor } from './catalogue.ts';
import { type Delivery } from './delivery.ts';
import type { Verified } from './verified.ts';
/**
 * Verifies that `delivery` is from the vendor `scheme` names or describes.
 *
 * What was proven is in the answer, and it is not the same for every vendor: see
 * {@link Verified}.
 *
 * @throws {@link Refused}, which says why the delivery is refused.
 */
export declare function verify(scheme: Vendor | Scheme, delivery: Delivery): Promise<Verified>;
