/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : v1_formats_2023.sas
  Purpose  : The format catalogue as it stood for the version 1.0 interim.
  Author   : Statistical Programming
  Created  : 2023-04-11
  Retired  : 2023-11-02, superseded by config/03_formats.sas
  ----------------------------------------------------------------------------
  Kept because the interim CSR tables were built with these labels and the
  reviewer may ask why a treatment name changed between the interim and the
  final.
  ----------------------------------------------------------------------------*/

proc format library = library;

   value $trtf
      "PBO" = "Placebo"
      "X10" = "XYZ Low Dose"
      "X20" = "XYZ High Dose";

   value $sexf
      "M" = "Male"
      "F" = "Female"
      "U" = "Unknown";

run;
