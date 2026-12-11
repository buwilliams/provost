"""The box: the cards of one kitchen."""

from cards import Card


class Box:
    def __init__(self):
        self.cards = []

    def add(self, name, ingredients, steps):
        card = Card(name, ingredients, steps)
        self.cards.append(card)
        return card

    def search(self, ingredient):
        return [card for card in self.cards if card.has(ingredient)]


if __name__ == "__main__":
    box = Box()
    box.add("Flat bread", ["flour", "water", "salt"], ["Mix.", "Rest.", "Bake."])
    for card in box.search("flour"):
        print(card.printed())
