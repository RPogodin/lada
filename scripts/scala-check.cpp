// Optional verification against the independent Surge tuning-library.
// Compile as C++20 with the directory containing Tunings.h on the include path.
#include "Tunings.h"
#include <iostream>
#include <iomanip>
int main(int argc, char **argv){
    if (argc != 3) return 2;
    try {
        Tunings::Tuning table(Tunings::readSCLFile(argv[1]), Tunings::readKBMFile(argv[2]));
        std::cout << std::setprecision(17);
        for(int key=0; key < 128; ++key)
            std::cout << table.frequencyForMidiNote(key) << '\n';
    } catch (const std::exception& e) {
        std::cerr << e.what() << '\n';
        return 1;
    }
    return 0;
}
