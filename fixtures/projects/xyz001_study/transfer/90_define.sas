/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 90_define.sas
  Purpose  : Generate define.xml and the reviewer's guides for the submission.
  Inputs   : ADAM.*, SDTM.*, REF.SPEC_METADATA
  Output   : output/define.xml, output/adrg.pdf
  Author   : Statistical Programming
  Created  : 2024-03-04
  ----------------------------------------------------------------------------
  define.xml is generated from the specification workbook rather than from the
  datasets, so a variable that exists in the data and not in the spec is a
  finding rather than something the tool quietly documents.
  ----------------------------------------------------------------------------*/

/* The define generator is a validated corporate standard, versioned by the
   standards group and not with this study. */
%include "\\corp-standards\sas\define_xml\v2_1\define_generator.sas";

%assert_exists(data=ref.spec_metadata, minobs=1);

%define_xml(spec=ref.spec_metadata,
            datapath=&root/data/adam,
            out=&root/output/define.xml,
            standard=ADaM-IG-1.3);

%define_xml(spec=ref.spec_metadata,
            datapath=&root/data/sdtm,
            out=&root/output/define-sdtm.xml,
            standard=SDTM-IG-3.4);
