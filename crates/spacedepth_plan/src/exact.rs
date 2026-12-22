//! Exact arithmetic for places where lines cross: vectors of i128, and fractions of them. A function
//! gives None where a number would not be in range.

use crate::geometry::Point;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Vector {
    pub x: i128,
    pub y: i128,
}

impl Vector {
    /// The vector from p to q. Each part is below 2^63 in magnitude.
    pub fn between(p: Point, q: Point) -> Vector {
        Vector { x: q.x() as i128 - p.x() as i128, y: q.y() as i128 - p.y() as i128 }
    }

    pub fn cross(self, other: Vector) -> Option<i128> {
        self.x.checked_mul(other.y)?.checked_sub(self.y.checked_mul(other.x)?)
    }

    pub fn dot(self, other: Vector) -> Option<i128> {
        self.x.checked_mul(other.x)?.checked_add(self.y.checked_mul(other.y)?)
    }

    pub fn reversed(self) -> Vector {
        Vector { x: -self.x, y: -self.y }
    }

    pub fn same_direction(self, other: Vector) -> Option<bool> {
        Some(self.cross(other)? == 0 && self.dot(other)? > 0)
    }

    /// The order of directions, counter-clockwise from the positive x axis.
    pub fn compare_angles(self, other: Vector) -> Option<Ordering> {
        // Angles in [0°, 180°) come before those in [180°, 360°).
        let second_half = |v: Vector| !(v.y > 0 || (v.y == 0 && v.x > 0));
        let halves = second_half(self).cmp(&second_half(other));
        Some(halves.then(0.cmp(&self.cross(other)?)))
    }

    /// Is d strictly inside the counter-clockwise turn from `self` to `other`? (A turn from a direction to
    /// itself does not occur; two opposite directions make a turn of 180°.)
    pub fn turn_holds(self, other: Vector, d: Vector) -> Option<bool> {
        Some(match self.cross(other)?.signum() {
            1 => self.cross(d)? > 0 && d.cross(other)? > 0,
            -1 => !(other.cross(d)? >= 0 && d.cross(self)? >= 0),
            _ => self.cross(d)? > 0,
        })
    }
}

/// A fraction with a positive denominator. It is not reduced; the order compares the values.
#[derive(Clone, Copy, Debug)]
pub struct Fraction {
    numerator: i128,
    denominator: i128,
}

impl Fraction {
    pub const ONE: Fraction = Fraction { numerator: 1, denominator: 1 };

    /// None if the denominator is 0.
    pub fn new(numerator: i128, denominator: i128) -> Option<Fraction> {
        match denominator.signum() {
            1 => Some(Fraction { numerator, denominator }),
            -1 => Some(Fraction { numerator: numerator.checked_neg()?, denominator: denominator.checked_neg()? }),
            _ => None,
        }
    }

    /// -1, 0 or 1.
    pub fn sign(self) -> i128 {
        self.numerator.signum()
    }

    /// This fraction of c, rounded to the nearest integer (halves away from zero): the whole part times c,
    /// and the rest by long division over the bits of c, so that no product needs more than 128 bits.
    fn of(self, c: i128) -> Option<i128> {
        let negative = (self.numerator < 0) != (c < 0);
        let (n, d, m) = (self.numerator.unsigned_abs(), self.denominator.unsigned_abs(), c.unsigned_abs());
        let rest = n % d;
        let (mut quotient, mut remainder) = (0u128, 0u128);
        for bit in (0..128 - m.leading_zeros()).rev() {
            // d ≤ 2^127 and the parts are below d, so each sum is below 2^128.
            quotient = quotient.checked_mul(2)?;
            remainder *= 2;
            if remainder >= d {
                remainder -= d;
                quotient += 1;
            }
            if m >> bit & 1 == 1 {
                remainder += rest;
                if remainder >= d {
                    remainder -= d;
                    quotient = quotient.checked_add(1)?;
                }
            }
        }
        if remainder * 2 >= d {
            quotient = quotient.checked_add(1)?;
        }
        let size = i128::try_from((n / d).checked_mul(m)?.checked_add(quotient)?).ok()?;
        Some(if negative { -size } else { size })
    }

    /// The point base + self · c, rounded to the nearest nano-unit.
    pub fn along(self, base: Point, c: Vector) -> Option<Point> {
        let coordinate = |from: i64, part: i128| i64::try_from((from as i128).checked_add(self.of(part)?)?).ok();
        Point::new(coordinate(base.x(), c.x)?, coordinate(base.y(), c.y)?)
    }
}

impl Ord for Fraction {
    fn cmp(&self, other: &Fraction) -> Ordering {
        self.sign().cmp(&other.sign()).then_with(|| {
            let left = wide_product(self.numerator.unsigned_abs(), other.denominator.unsigned_abs());
            let right = wide_product(other.numerator.unsigned_abs(), self.denominator.unsigned_abs());
            if self.sign() < 0 { right.cmp(&left) } else { left.cmp(&right) }
        })
    }
}

impl PartialOrd for Fraction {
    fn partial_cmp(&self, other: &Fraction) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Fraction {
    fn eq(&self, other: &Fraction) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Fraction {}

/// a·b as (high, low) halves of 128 bits. (`u128::carrying_mul` is not stable in Rust yet.)
fn wide_product(a: u128, b: u128) -> (u128, u128) {
    const HALF: u128 = u64::MAX as u128;
    let (a1, a0) = (a >> 64, a & HALF);
    let (b1, b0) = (b >> 64, b & HALF);
    let (p00, p01, p10, p11) = (a0 * b0, a0 * b1, a1 * b0, a1 * b1);
    let middle = (p00 >> 64) + (p01 & HALF) + (p10 & HALF);
    let low = (p00 & HALF) | (middle << 64);
    let high = p11 + (p01 >> 64) + (p10 >> 64) + (middle >> 64);
    (high, low)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn products_of_256_bits() {
        assert_eq!(wide_product(u128::MAX, u128::MAX), (u128::MAX - 1, 1));
        assert_eq!(wide_product(1 << 100, 1 << 100), (1 << 72, 0));
        assert_eq!(wide_product(u64::MAX as u128, 3), (0, 3 * u64::MAX as u128));
    }

    #[test]
    fn fractions_compare_by_value() {
        let f = |n, d| Fraction::new(n, d).unwrap();
        assert_eq!(f(1, 2), f(-3, -6));
        assert!(f(-1, 2) < f(-1, 3) && f(-1, 3) < f(0, 5) && f(1, 3) < f(1, 2));
        assert!(f(i128::MAX - 1, i128::MAX) < Fraction::ONE);
        assert!(Fraction::new(1, 0).is_none());
    }

    #[test]
    fn parts_are_rounded_to_nearest() {
        let f = |n, d| Fraction::new(n, d).unwrap();
        assert_eq!([f(1, 3).of(10), f(1, 4).of(10), f(-1, 4).of(10), f(7, 2).of(-3)], [Some(3), Some(3), Some(-3), Some(-11)]);
        assert_eq!(f(i128::MAX - 1, i128::MAX).of(1 << 62), Some(1 << 62));
        assert_eq!(f(i128::MAX, 1).of(2), None);
    }

    #[test]
    fn angles_go_counter_clockwise() {
        let round = [(1, 0), (2, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)].map(|(x, y)| Vector { x, y });
        for (i, a) in round.iter().enumerate() {
            for (j, b) in round.iter().enumerate() {
                assert_eq!(a.compare_angles(*b), Some(i.cmp(&j)));
                for (k, d) in round.iter().enumerate().filter(|_| i != j) {
                    let steps = |from: usize, to: usize| (to + 8 - from) % 8;
                    assert_eq!(a.turn_holds(*b, *d), Some(k != i && steps(i, k) < steps(i, j)), "{i} {j} {k}");
                }
            }
        }
    }
}
