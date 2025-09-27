use std::collections::{BTreeMap, HashMap};
use linked_hash_map::LinkedHashMap;

use crate::types::{OrderBook, Side};

type OrderQueue = LinkedHashMap<u64, i64>;

pub struct OrderBookImpl {
    bids: BTreeMap<i64, OrderQueue>,
    asks: BTreeMap<i64, OrderQueue>,
    order_map: HashMap<u64, OrderMeta>,
    total_vol: i64,
    total_ntnl: i64,
}

struct OrderMeta {
    side: Side,
    price: i64,
}

impl OrderBookImpl {
    fn get_sides(&mut self, side: Side) -> (&mut BTreeMap<i64, OrderQueue>, &mut BTreeMap<i64, OrderQueue>) {
        match side {
            Side::Bid => (&mut self.bids, &mut self.asks),
            Side::Ask => (&mut self.asks, &mut self.bids),
        }
    }

    fn match_against(&mut self, side: Side, price: i64, size: &mut i64) {
        while *size > 0 {
            let best_price = match side {
                Side::Bid => self.asks.first_key_value().map(|(&p, _)| p),
                Side::Ask => self.bids.last_key_value().map(|(&p, _)| p),
            };
            let Some(best_price) = best_price else { break; };
            if !Self::price_match(side, price, best_price) {
                break;
            }
            let opp_side = match side {
                Side::Bid => &mut self.asks,
                Side::Ask => &mut self.bids,
            };
            if let Some(queue) = opp_side.get_mut(&best_price) {
                while *size > 0 {
                    let order_id = match queue.front() {
                        Some((&id,_)) => id,
                        None => break,
                    };
                    let Some(resting_size) = queue.get_mut(&order_id) else { break; };
                    let trade = (*size).min(*resting_size);
                    *size -= trade;
                    *resting_size -= trade;
                    self.total_vol += trade;
                    self.total_ntnl += trade * best_price;
                    if *resting_size == 0 {
                        queue.pop_front();
                        self.order_map.remove(&order_id);
                    }
                }
                if queue.is_empty() {
                    opp_side.remove(&best_price);
                }
            }
        }
    }

    fn price_match(side : Side, price: i64, best_price: i64) -> bool {
        match side {
            Side::Bid => best_price <= price, 
            Side::Ask => best_price >= price,
        }
    }

    fn insert_new_resting(&mut self, id: u64, side: Side, price: i64, size: i64) {
        let (own_side, _) = self.get_sides(side);
        let queue = own_side.entry(price).or_insert_with(OrderQueue::new);
        queue.insert(id, size);
        self.order_map.insert(id, OrderMeta {side, price} );
    }
}

impl OrderBook for OrderBookImpl {
    fn new_book() -> Self {
        Self {
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
            order_map: HashMap::new(),
            total_vol: 0,
            total_ntnl: 0,
        }
    }

    fn add_order(&mut self, id: u64, side: Side, size: i64, price: i64) {
        let mut order_size = size;
        self.match_against(side, price, &mut order_size);
        if order_size > 0 {
            self.insert_new_resting(id, side, price, order_size);
        }
    }

    fn cancel_order(&mut self, id: u64) {
        let Some(meta) = self.order_map.remove(&id) else { return; };
        let (own_side, _) = self.get_sides(meta.side);
        if let Some(queue) = own_side.get_mut(&meta.price) {
            queue.remove(&id);
            if queue.is_empty() {
                own_side.remove(&meta.price);
            }
        }
    }

    fn get_vol(&self) -> i64 {
        self.total_vol
    }

    fn get_ntnl_vol(&self) -> i64 {
        self.total_ntnl
    }
}
