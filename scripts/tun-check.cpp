// Optional independent check. See docs/BUILD.md for the AnaMark library.
#include "TUN_Scale.h"
#include <cmath>
#include <iomanip>
#include <iostream>

int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    TUN::CSingleScale scale;
    if (scale.Read(argv[1]) != 1) {
        std::cerr << "Cannot read " << argv[1] << '\n';
        return 2;
    }
    std::cout << std::setprecision(17);
    for (int key = 0; key < 128; ++key) {
        const double hz = scale.GetMIDINoteFreqHz(key);
        if (!std::isfinite(hz) || hz <= 0)
            return 3;
        std::cout << hz << '\n';
    }
}
