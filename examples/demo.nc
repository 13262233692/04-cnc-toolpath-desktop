%
( Example CNC G-Code Program - Circle & Square Pocket Milling )
( Generated for testing the CNC Toolpath Controller )
( Material: Aluminum, Tool: 10mm End Mill )

G90 G54 G17        ( Absolute mode, Work offset, XY plane )
G21                ( Units: millimeters )
G40 G49 G80        ( Cancel comp cycles )
T1 M6              ( Select tool 1 - 10mm End Mill )
G43 H1             ( Tool length compensation )
S2500 M3           ( Spindle on CW, 2500 RPM )
G00 Z50.0          ( Rapid to safety height )
M08                ( Coolant on )

( ============================================ )
( Outer square profile: 100mm x 100mm )
( Origin at center, Z0 = top of stock )
( ============================================ )

G00 X-60.0 Y-60.0  ( Rapid to start position )
G00 Z5.0           ( Rapid to 5mm above stock )
G01 Z-5.0 F100.0   ( Plunge to depth -5mm at 100mm/min )

( Start of square profile )
G01 X60.0 Y-60.0 F800.0
G01 X60.0 Y60.0
G01 X-60.0 Y60.0
G01 X-60.0 Y-60.0

( Second pass )
G01 Z-10.0 F100.0
G01 X60.0 Y-60.0 F800.0
G01 X60.0 Y60.0
G01 X-60.0 Y60.0
G01 X-60.0 Y-60.0

( Third pass )
G01 Z-15.0 F100.0
G01 X60.0 Y-60.0 F800.0
G01 X60.0 Y60.0
G01 X-60.0 Y60.0
G01 X-60.0 Y-60.0

G00 Z5.0           ( Retract to clearance height )

( ============================================ )
( Inner circular pocket, center at origin )
( Diameter 60mm, step-down 5mm )
( ============================================ )

G00 X30.0 Y0.0     ( Rapid to circle start point )
G00 Z5.0

G01 Z-5.0 F80.0    ( First depth pass )
G02 I-30.0 J0.0    ( Full circle CW )

G01 Z-10.0 F80.0   ( Second depth pass )
G02 I-30.0 J0.0

G01 Z-15.0 F80.0   ( Third depth pass )
G02 I-30.0 J0.0

G00 Z5.0           ( Retract )

( ============================================ )
( Circular pattern: 8 holes, PCD 80mm )
( Each hole: drill cycle simulation )
( ============================================ )

#1 = 8             ( Number of holes )
#2 = 0             ( Hole counter )
#3 = 40.0          ( PCD radius )

WHILE [#2 LT #1] DO1
  #4 = [#2 * 360 / #1]
  #5 = [#3 * COS[#4]]
  #6 = [#3 * SIN[#4]]

  G00 X#5 Y#6
  G00 Z3.0
  G01 Z-20.0 F50.0
  G00 Z5.0

  #2 = [#2 + 1]
END1

( ============================================ )
( Center mark: star pattern )
( ============================================ )

G00 X0.0 Y-20.0
G00 Z3.0
G01 Z-2.0 F50.0
G01 X19.026 Y6.180 F400.0
G01 X-11.756 Y-16.180
G01 X11.756 Y-16.180
G01 X-19.026 Y6.180
G01 X0.0 Y-20.0
G00 Z5.0

( ============================================ )
( End of program )
( ============================================ )

G00 Z50.0          ( Rapid retract to safety height )
M09                ( Coolant off )
M05                ( Spindle off )
G91 G28 Z0.0       ( Return Z to machine home )
G91 G28 X0.0 Y0.0  ( Return XY to machine home )
G90                ( Back to absolute mode )
M30                ( Program end and reset )
%
